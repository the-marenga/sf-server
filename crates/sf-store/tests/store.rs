use sf_data::Portrait;
use sf_domain::GameError;
use sf_store::{
    ItemIdent, ItemMove, NewCharacter, QuestSkip, Store, StoreError,
};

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

fn exec(db: &std::path::Path, sql: &str, params: impl rusqlite::Params) {
    rusqlite::Connection::open(db)
        .unwrap()
        .execute(sql, params)
        .unwrap();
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
        exec(
            &db,
            "INSERT INTO character_items (character_id, container, slot, item_type)
             VALUES (?1, 'bag', ?2, 3)",
            rusqlite::params![id, slot],
        );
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
    exec(
        &db,
        "UPDATE taverns SET quicksand = 0 WHERE character_id = ?1",
        rusqlite::params![id],
    );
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

    exec(
        &db,
        "UPDATE characters SET mushrooms = 0 WHERE id = ?1",
        rusqlite::params![id],
    );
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
    exec(
        &db,
        "UPDATE taverns SET tfa = 1 WHERE character_id = ?1",
        rusqlite::params![id],
    );
    assert!(matches!(
        store
            .start_quest_with_overwrite(id, 1, true, now + 40)
            .await,
        Err(StoreError::Game(GameError::NotEnoughAdventure))
    ));
    assert_eq!(store.load_poll_snapshot(id).await.unwrap().activity.typ, 0);

    // Daily reset restores thirst and beer count once per local day.
    exec(
        &db,
        "UPDATE taverns SET tfa = 123, beer_drunk = 5, day = '2000-01-01'
         WHERE character_id = ?1",
        rusqlite::params![id],
    );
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
    exec(
        &db,
        "UPDATE characters SET mount_end = ?1 WHERE id = ?2",
        rusqlite::params![now - 1, id],
    );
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

#[tokio::test]
async fn generated_shops_quests_and_rewards_use_shared_catalog_path() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();

    store
        .create_character(NewCharacter {
            world_id,
            name: "GenHero".to_string(),
            mail: "gen@example.com".to_string(),
            pw_hash: "hash".to_string(),
            class: 4,
            race: 2,
            gender: 1,
            crypto_key: "0123456789abcdef".to_string(),
            portrait: portrait(),
        })
        .await
        .unwrap();
    let id = store
        .find_login(world_id, "GenHero")
        .await
        .unwrap()
        .unwrap()
        .id;
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(snapshot.character.class, 4);

    for container in ["shop_weapon", "shop_magic"] {
        let shop: Vec<_> = snapshot
            .items
            .iter()
            .filter(|item| item.container == container)
            .collect();
        assert_eq!(shop.len(), 6, "{container} has six offers");
        for item in shop {
            assert!(sf_data::is_valid_base_model_id(item.model_id % 1000));
            assert!(item.quality > 0);
            if (1..=7).contains(&item.item_type) {
                assert_eq!(
                    item.model_id / 1000,
                    sf_data::shop_class_for(4, item.item_type) - 1
                );
                assert!(sf_data::item_can_be_equipped_by(
                    4, item.item_type, item.model_id
                ));
            }
        }
    }

    let offered = &snapshot.quests[0];
    let template_id = offered.item.expect("quest offers an item");
    let template = sf_data::item_template(template_id).unwrap();
    assert!(template.required_level <= snapshot.character.level);
    assert!(sf_data::template_is_compatible_with_class(template, 4));
    let expected = sf_domain::item_instance_from_template(template, 4);
    assert!(sf_data::is_valid_base_model_id(expected.model_id % 1000));

    let now = 1_800_000_000;
    store.start_quest(id, 1, now).await.unwrap();
    let active = store.load_poll_snapshot(id).await.unwrap();
    let finished = store
        .finish_quest(id, active.activity.busy_until + 1)
        .await
        .unwrap();
    assert_eq!(finished.item_template_id, Some(template_id));
    let after = store.load_poll_snapshot(id).await.unwrap();
    let reward = after
        .items
        .iter()
        .find(|item| item.container == "bag")
        .expect("quest reward inserted in bag");
    assert_eq!(reward.item_type, expected.item_type);
    assert_eq!(reward.model_id, expected.model_id);
    assert_eq!(reward.quality, expected.quality);
    assert_eq!(reward.value1, expected.value1);
    assert_eq!(reward.value2, expected.value2);
    assert_eq!(reward.atr_typ1, expected.atr_typ1);
    assert_eq!(reward.atr_val1, expected.atr_val1);
    assert_eq!(reward.silver, expected.silver);
    assert_eq!(reward.mushrooms, expected.mushrooms);
    assert_eq!(after.quests.len(), 3);
    assert!(after.quests.iter().all(|q| q.item.is_some()));
}

#[tokio::test]
async fn high_level_shops_use_common_localized_models() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();
    store
        .create_character(NewCharacter {
            world_id,
            name: "HighHero".to_string(),
            mail: "high@example.com".to_string(),
            pw_hash: "hash".to_string(),
            class: 1,
            race: 2,
            gender: 1,
            crypto_key: "0123456789abcdef".to_string(),
            portrait: portrait(),
        })
        .await
        .unwrap();
    let id = store
        .find_login(world_id, "HighHero")
        .await
        .unwrap()
        .unwrap()
        .id;
    exec(
        &db,
        "UPDATE characters SET level = 200 WHERE id = ?1",
        rusqlite::params![id],
    );
    exec(
        &db,
        "DELETE FROM character_items WHERE character_id = ?1 AND container IN ('shop_weapon', 'shop_magic')",
        rusqlite::params![id],
    );
    store.ensure_shops(id).await.unwrap();
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    let shop_items: Vec<_> = snapshot
        .items
        .iter()
        .filter(|item| {
            item.container == "shop_weapon" || item.container == "shop_magic"
        })
        .collect();
    assert_eq!(shop_items.len(), 12);
    let common_models = shop_items
        .iter()
        .filter(|item| item.model_id % 1000 < 50)
        .count();
    assert!(
        common_models >= 9,
        "shops should be mostly normal items, got {common_models}/12"
    );
    for item in shop_items {
        assert!(item.quality > 1);
    }
    assert!(
        snapshot
            .items
            .iter()
            .filter(|item| item.container == "shop_weapon")
            .any(|item| item.item_type == 1)
    );
    assert!(
        snapshot
            .items
            .iter()
            .filter(|item| item.container == "shop_weapon")
            .any(|item| item.item_type == 2)
    );
}

#[tokio::test]
async fn buying_into_occupied_equipment_moves_old_item_to_bag_and_rerolls_shop()
{
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();
    store
        .create_character(NewCharacter {
            world_id,
            name: "EquipBuyer".to_string(),
            mail: "equip@example.com".to_string(),
            pw_hash: "hash".to_string(),
            class: 1,
            race: 2,
            gender: 1,
            crypto_key: "0123456789abcdef".to_string(),
            portrait: portrait(),
        })
        .await
        .unwrap();
    let id = store
        .find_login(world_id, "EquipBuyer")
        .await
        .unwrap()
        .unwrap()
        .id;
    store.ensure_shops(id).await.unwrap();
    exec(
        &db,
        "UPDATE characters SET silver = 1000000 WHERE id = ?1",
        rusqlite::params![id],
    );

    let buy = |item: &sf_domain::ItemInstanceData,
               to_place: i64,
               to_pos: i64| ItemMove {
        from_place: 3,
        from_pos: item.slot + 1,
        to_place,
        to_pos,
        ident: ItemIdent {
            item_type: item.item_type,
            model_id: item.model_id,
            price: item.silver,
            mushroom_price: item.mushrooms,
        },
    };
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    let first = snapshot
        .items
        .iter()
        .find(|item| item.container == "shop_weapon" && item.item_type == 1)
        .cloned()
        .expect("shop weapon");
    store.apply_item_move(id, &buy(&first, 1, 9)).await.unwrap();
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    assert!(snapshot.items.iter().any(|item| {
        item.container == "equipment"
            && item.slot == 8
            && item.model_id == first.model_id
    }));
    assert!(!snapshot.items.iter().any(|item| item.container == "bag"));

    let second = snapshot
        .items
        .iter()
        .find(|item| item.container == "shop_weapon" && item.item_type == 1)
        .cloned()
        .expect("rerolled shop weapon");
    store
        .apply_item_move(id, &buy(&second, 1, 9))
        .await
        .unwrap();
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    assert!(snapshot.items.iter().any(|item| {
        item.container == "equipment"
            && item.slot == 8
            && item.model_id == second.model_id
    }));
    assert!(snapshot.items.iter().any(|item| {
        item.container == "bag"
            && item.slot == 0
            && item.model_id == first.model_id
            && item.item_type == first.item_type
    }));
    assert!(snapshot.items.iter().any(|item| {
        item.container == "shop_weapon" && item.slot == first.slot
    }));

    // If making room for the displaced item is impossible, reject cleanly.
    for slot in 1..sf_data::BAG_SLOTS {
        exec(
            &db,
            "INSERT INTO character_items
             (character_id, container, slot, item_type, model_id)
             VALUES (?1, 'bag', ?2, 3, 2)",
            rusqlite::params![id, slot],
        );
    }
    let snapshot = store.load_poll_snapshot(id).await.unwrap();
    let third = snapshot
        .items
        .iter()
        .find(|item| item.container == "shop_weapon" && item.item_type == 1)
        .cloned()
        .expect("third shop weapon");
    let silver_before = snapshot.character.silver;
    assert!(matches!(
        store.apply_item_move(id, &buy(&third, 1, 9)).await,
        Err(StoreError::Game(GameError::InventoryFull))
    ));
    let after = store.load_poll_snapshot(id).await.unwrap();
    assert_eq!(after.character.silver, silver_before);
    assert!(after.items.iter().any(|item| {
        item.container == "shop_weapon"
            && item.slot == third.slot
            && item.model_id == third.model_id
    }));
}

#[tokio::test]
async fn migrations_are_tracked_and_not_replayed() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    let store = Store::connect(&db).await.unwrap();
    let world_id = store.ensure_world("", "Test").await.unwrap();
    drop(store);

    let conn = rusqlite::Connection::open(&db).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    drop(conn);

    let store = Store::connect(&db).await.unwrap();
    assert_eq!(store.ensure_world("", "Test").await.unwrap(), world_id);
    assert_eq!(
        store.list_worlds().await.unwrap(),
        vec![(world_id, "".to_string())]
    );
}
