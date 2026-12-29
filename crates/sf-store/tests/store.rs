use sf_data::Portrait;
use sf_domain::GameError;
use sf_store::{NewCharacter, QuestSkip, Store, StoreError};

fn portrait() -> Portrait {
    Portrait {
        mouth: 4,
        hair: 303,
        eyebrows: 301,
        eyes: 4,
        beard: 301,
        nose: 6,
        ears: 3,
        extra: 3,
        horns: 3,
    }
}

#[tokio::test]
async fn create_login_snapshot_and_quest_flow() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();

    store
        .create_character(NewCharacter {
            world_id,
            name: "Hero".to_string(),
            mail: "hero@example.com".to_string(),
            pw_hash: "hash".to_string(),
            class: 13,
            race: 2,
            gender: 1,
            crypto_key: "0123456789abcdef".to_string(),
            portrait: portrait(),
        })
        .await
        .unwrap();
    assert!(store.name_exists(world_id, "hero").await.unwrap());
    assert!(matches!(
        store
            .create_character(NewCharacter {
                world_id,
                name: "hero".to_string(),
                mail: "hero2@example.com".to_string(),
                pw_hash: "hash".to_string(),
                class: 1,
                race: 1,
                gender: 1,
                crypto_key: "0123456789abcdef".to_string(),
                portrait: portrait(),
            })
            .await,
        Err(sf_store::StoreError::Game(
            sf_domain::GameError::CharacterExists
        ))
    ));

    let login = store.find_login(world_id, "hero").await.unwrap().unwrap();
    assert_eq!(login.name, "Hero");
    let session = store.create_session(&login).await.unwrap();
    assert_eq!(session.player_id, login.id);
    let found = store
        .session_by_crypto_id(world_id, &session.crypto_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.session_id, session.session_id);

    let arena1 = store
        .refresh_arena(login.id, world_id, 1_800_000_000)
        .await
        .unwrap();
    let arena2 = store
        .refresh_arena(login.id, world_id, 1_800_000_100)
        .await
        .unwrap();
    assert_eq!(arena1.enemy_ids, arena2.enemy_ids);

    let snapshot = store.load_poll_snapshot(login.id).await.unwrap();
    assert_eq!(snapshot.character.name, "Hero");
    assert_eq!(snapshot.character.level, 1);
    assert_eq!(snapshot.character.silver, 100);
    assert_eq!(snapshot.character.mushrooms, 30);
    assert_eq!(snapshot.character.class, 13);
    assert_eq!(snapshot.expeditions.len(), 2);
    assert!(sf_data::QUEST_MONSTERS.contains(&snapshot.quests[0].monster));
    assert!(snapshot.quests.iter().all(|q| q.item.is_some()));

    let now = 1_800_000_000;
    store.start_quest(login.id, 1, now).await.unwrap();
    let snapshot = store.load_poll_snapshot(login.id).await.unwrap();
    assert_eq!(snapshot.activity.typ, 2);
    assert_eq!(snapshot.activity.sub_type, 1);
    let finished = store
        .finish_quest(login.id, snapshot.activity.busy_until + 1)
        .await
        .unwrap();
    assert!(finished.silver > 0);
    assert!(finished.xp > 0);
    assert!(finished.item_template_id.is_some());
    let snapshot = store.load_poll_snapshot(login.id).await.unwrap();
    assert_eq!(snapshot.activity.typ, 0);
    assert_eq!(snapshot.character.silver, 100 + finished.silver);
    let bag_items: Vec<_> = snapshot
        .items
        .iter()
        .filter(|item| item.container == "bag")
        .collect();
    assert_eq!(bag_items.len(), 1);
    let item = bag_items[0];
    assert_eq!(item.container, "bag");
    assert_eq!(item.slot, 0);
    assert!(item.item_type > 0);
    assert!(snapshot.quests.iter().all(|q| q.item.is_some()));

    let (chars, guilds) = store.world_counts(world_id).await.unwrap();
    assert_eq!((chars, guilds), (1, 0));
    assert_eq!(store.list_worlds().await.unwrap().len(), 1);
}

async fn create_character(store: &Store, world_id: i64, name: &str) -> i64 {
    store
        .create_character(NewCharacter {
            world_id,
            name: name.to_string(),
            mail: format!("{name}@example.com"),
            pw_hash: "hash".to_string(),
            class: 13,
            race: 2,
            gender: 1,
            crypto_key: "0123456789abcdef".to_string(),
            portrait: portrait(),
        })
        .await
        .unwrap();
    store.find_login(world_id, name).await.unwrap().unwrap().id
}

#[tokio::test]
async fn quest_lifecycle_transitions_skip_inventory_and_daily_reset() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();
    let id = create_character(&store, world_id, "Quester").await;
    let now = 1_800_000_000;

    // Fill the backpack so item rewards have nowhere to go.
    for slot in 0..sf_data::BAG_SLOTS {
        sqlx::query(
            "INSERT INTO character_items (character_id, container, slot, item_type)
             VALUES (?, 'bag', ?, 3)",
        )
        .bind(id)
        .bind(slot)
        .execute(store.pool())
        .await
        .unwrap();
    }

    let before = store.load_poll_snapshot(id).await.unwrap();
    let quest1_len = before.quests[0].length;
    assert!(before.quests.iter().all(|q| q.item.is_some()));

    // Starting a quest with an item reward and a full bag requires the
    // overwrite acknowledgement flag.
    assert!(matches!(
        store.start_quest(id, 1, now).await,
        Err(StoreError::Game(GameError::InventoryFull))
    ));
    assert_eq!(store.load_poll_snapshot(id).await.unwrap().activity.typ, 0);

    store
        .start_quest_with_overwrite(id, 1, true, now)
        .await
        .unwrap();
    let started = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(started.activity.typ, 2);
    assert_eq!(started.activity.sub_type, 1);
    assert_eq!(started.tavern.tfa, sf_data::STARTING_TFA - quest1_len);

    // Normal finish is refused while time remains.
    assert!(matches!(
        store.finish_quest(id, now + 1).await,
        Err(StoreError::Game(GameError::AdventureStillRunning))
    ));

    // Mushroom skip charges one mushroom per started 10 minutes.
    let remaining = quest1_len - 1;
    let mushroom_cost = (remaining + 599) / 600;
    let mushrooms_before = started.character.mushrooms;
    let silver_before = started.character.silver;
    let finished = store
        .finish_quest_with_skip(id, QuestSkip::Mushroom, now + 1)
        .await
        .unwrap();
    assert!(finished.item_lost);
    let after_skip = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(after_skip.activity.typ, 0);
    assert_eq!(
        after_skip.character.mushrooms,
        mushrooms_before - mushroom_cost + finished.mushrooms
    );
    assert_eq!(after_skip.character.silver, silver_before + finished.silver);
    let bag_items = after_skip
        .items
        .iter()
        .filter(|item| item.container == "bag")
        .count();
    assert_eq!(bag_items, sf_data::BAG_SLOTS as usize);

    // Stopping when idle is rejected.
    assert!(matches!(
        store.stop_quest(id).await,
        Err(StoreError::Game(GameError::NotOnQuest))
    ));

    // Cancelling a running quest clears activity without paying out or
    // refunding thirst, and the offer stays available.
    store
        .start_quest_with_overwrite(id, 2, true, now + 5)
        .await
        .unwrap();
    let running = store.load_poll_snapshot(id).await.unwrap();
    store.stop_quest(id).await.unwrap();
    let stopped = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(stopped.activity.typ, 0);
    assert_eq!(stopped.tavern.tfa, running.tavern.tfa);
    assert_eq!(stopped.character.silver, running.character.silver);
    assert_eq!(stopped.quests[1].length, running.quests[1].length);
    assert!(matches!(
        store.stop_quest(id).await,
        Err(StoreError::Game(GameError::NotOnQuest))
    ));

    // Quicksand skip consumes one hourglass.
    store
        .start_quest_with_overwrite(id, 3, true, now + 10)
        .await
        .unwrap();
    let before_glass = store.load_poll_snapshot(id).await.unwrap();
    let glass_result = store
        .finish_quest_with_skip(id, QuestSkip::Quicksand, now + 11)
        .await
        .unwrap();
    let after_glass = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(after_glass.activity.typ, 0);
    assert_eq!(
        after_glass.tavern.quicksand,
        before_glass.tavern.quicksand - 1
    );
    assert_eq!(
        after_glass.character.silver,
        before_glass.character.silver + glass_result.silver
    );

    // Missing skips fail without changing the active quest.
    sqlx::query("UPDATE taverns SET quicksand = 0 WHERE character_id = ?")
        .bind(id)
        .execute(store.pool())
        .await
        .unwrap();
    store
        .start_quest_with_overwrite(id, 1, true, now + 20)
        .await
        .unwrap();
    let before_failed = store.load_poll_snapshot(id).await.unwrap();
    assert!(matches!(
        store
            .finish_quest_with_skip(id, QuestSkip::Quicksand, now + 21)
            .await,
        Err(StoreError::Game(GameError::BadRequest))
    ));
    let after_failed = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(after_failed.activity.typ, 2);
    assert_eq!(
        after_failed.character.silver,
        before_failed.character.silver
    );
    store.stop_quest(id).await.unwrap();

    sqlx::query("UPDATE characters SET mushrooms = 0 WHERE id = ?")
        .bind(id)
        .execute(store.pool())
        .await
        .unwrap();
    store
        .start_quest_with_overwrite(id, 2, true, now + 30)
        .await
        .unwrap();
    assert!(matches!(
        store
            .finish_quest_with_skip(id, QuestSkip::Mushroom, now + 31)
            .await,
        Err(StoreError::Game(GameError::NotEnoughCoins))
    ));
    assert_eq!(store.load_poll_snapshot(id).await.unwrap().activity.typ, 2);
    store.stop_quest(id).await.unwrap();

    // Not enough thirst for adventure rejects starting without consuming.
    sqlx::query("UPDATE taverns SET tfa = 1 WHERE character_id = ?")
        .bind(id)
        .execute(store.pool())
        .await
        .unwrap();
    assert!(matches!(
        store
            .start_quest_with_overwrite(id, 1, true, now + 40)
            .await,
        Err(StoreError::Game(GameError::NotEnoughAdventure))
    ));
    assert_eq!(store.load_poll_snapshot(id).await.unwrap().activity.typ, 0);

    // Daily reset restores thirst and beer count once per local day.
    sqlx::query(
        "UPDATE taverns SET tfa = 123, beer_drunk = 5, day = '2000-01-01'
         WHERE character_id = ?",
    )
    .bind(id)
    .execute(store.pool())
    .await
    .unwrap();
    store.refresh_tavern_daily(id, now + 86_400).await.unwrap();
    let refreshed = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(refreshed.tavern.tfa, sf_data::STARTING_TFA);
    assert_eq!(refreshed.tavern.beer_drunk, 0);
}

#[tokio::test]
async fn mount_scales_quest_time_and_expires() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();
    let id = create_character(&store, world_id, "Rider").await;
    let now = 1_800_000_000;

    let before = store.load_poll_snapshot(id).await.unwrap();
    let quest_len = before.quests[0].length;
    store.buy_mount(id, 4, now).await.unwrap();

    store
        .start_quest_with_overwrite(id, 1, true, now)
        .await
        .unwrap();
    let mounted = store.load_poll_snapshot(id).await.unwrap();
    let expected = (quest_len as f32 * 0.5).ceil() as i64;
    assert_eq!(
        mounted.activity.busy_until - mounted.activity.started,
        expected
    );
    assert_eq!(mounted.tavern.tfa, sf_data::STARTING_TFA - expected);
    assert_eq!(mounted.character.mushrooms, 5);

    store
        .finish_quest(id, mounted.activity.busy_until)
        .await
        .unwrap();
    sqlx::query("UPDATE characters SET mount_end = ? WHERE id = ?")
        .bind(now - 1)
        .bind(id)
        .execute(store.pool())
        .await
        .unwrap();
    let next = store.load_poll_snapshot(id).await.unwrap();
    let next_len = next.quests[1].length;
    store
        .start_quest_with_overwrite(id, 2, true, now + 100)
        .await
        .unwrap();
    let expired = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(
        expired.activity.busy_until - expired.activity.started,
        next_len
    );
}
