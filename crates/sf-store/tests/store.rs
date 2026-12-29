use sf_data::Portrait;
use sf_store::{NewCharacter, Store};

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
