use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_store::{ItemIdent, ItemMove};

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;

pub async fn player_item_move(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let from_place = args.i(0, "from place")?;
    let from_pos = args.i(1, "from pos")?;
    let to_place = args.i(2, "to place")?;
    let to_pos = args.i(3, "to pos")?;
    let ident = ItemIdent {
        item_type: args.i(4, "item type")?,
        model_id: args.i(5, "model id")?,
        price: args.i(6, "price")?,
        mushroom_price: args.i(7, "mushroom price")?,
    };
    state
        .store
        .apply_item_move(
            session.player_id,
            &ItemMove {
                from_place,
                from_pos,
                to_place,
                to_pos,
                ident,
            },
        )
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_delta())
}

pub async fn player_new_wares(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let shop = args.i(0, "shop")?;
    state
        .store
        .refresh_shop(session.player_id, shop)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_delta())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dispatch;
    use crate::config::Config;
    use crate::state::AppState;
    use sf_domain::ItemInstanceData;
    use sf_protocol::{
        constants::{
            DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
        },
        crypto::{HASH_CONST, sha1_hash},
        wire::split_sections,
    };

    #[tokio::test]
    async fn shop_equip_companion_and_sell_flow() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let unauth = Session {
            player_id: -1,
            world_id: state.world_id,
            session_id: DEFAULT_SESSION_ID.to_string(),
            crypto_id: DEFAULT_CRYPTO_ID.to_string(),
            crypto_key: DEFAULT_CRYPTO_KEY.to_string(),
            login_count: 1,
        };
        dispatch(
            &state,
            unauth.clone(),
            "AccountCreate",
            CommandArguments(vec![
                "ItemHero", "secret", "item@example.com", "1", "2", "1",
                "4,303,301,4,301,6,3,3,3", "0", "", "en", "",
            ]),
        )
        .await
        .unwrap();
        let pw_hash = sha1_hash(&format!("secret{HASH_CONST}"));
        let full_hash = sha1_hash(&format!("{pw_hash}1"));
        let login = dispatch(
            &state,
            unauth,
            "AccountLogin",
            CommandArguments(vec![
                "ItemHero", &full_hash, "1", "unity3d_webplayer", "",
                "327000000000", "", "", "0", "2",
            ]),
        )
        .await
        .unwrap();
        let crypto_id = split_sections(&login)
            .into_iter()
            .find_map(|(key, value)| {
                (key == "cryptoid").then(|| value.to_string())
            })
            .unwrap();
        let session = state
            .store
            .session_by_crypto_id(state.world_id, &crypto_id)
            .await
            .unwrap()
            .unwrap();

        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        let weapon_slot = (0..6i64)
            .find(|slot| {
                snap.items.iter().any(|item| {
                    item.container == "shop_weapon"
                        && item.slot == *slot
                        && item.item_type == 1
                        && ((item.model_id & 0xFFFF) / 1000) == 0
                })
            })
            .expect("shop has a warrior weapon");
        let weapon = snap
            .items
            .iter()
            .find(|item| {
                item.container == "shop_weapon"
                    && item.slot == weapon_slot
                    && item.item_type == 1
            })
            .cloned()
            .unwrap();
        let silver_before = snap.character.silver;

        let buy_args = [
            "3".to_string(),
            (weapon_slot + 1).to_string(),
            "2".to_string(),
            "1".to_string(),
            weapon.item_type.to_string(),
            weapon.model_id.to_string(),
            weapon.silver.to_string(),
            weapon.mushrooms.to_string(),
        ];
        let buy_args_ref: Vec<&str> =
            buy_args.iter().map(String::as_str).collect();
        let buy = dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(buy_args_ref),
        )
        .await
        .unwrap();
        assert!(buy.contains("backpack:"));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, silver_before - weapon.silver);
        assert!(snap.items.iter().any(|item| {
            item.container == "bag"
                && item.slot == 0
                && item.item_type == weapon.item_type
                && item.model_id == weapon.model_id
        }));

        // Equip into the own weapon slot (wire position 9 = DB slot 8).
        let equip_args = [
            "2".to_string(),
            "1".to_string(),
            "1".to_string(),
            "9".to_string(),
            weapon.item_type.to_string(),
            weapon.model_id.to_string(),
            weapon.silver.to_string(),
            weapon.mushrooms.to_string(),
        ];
        let equip_args_ref: Vec<&str> =
            equip_args.iter().map(String::as_str).collect();
        let equip = dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(equip_args_ref),
        )
        .await
        .unwrap();
        assert!(equip.contains("ownplayersaveequipment:"));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snap.items.iter().any(|item| {
            item.container == "equipment"
                && item.slot == 8
                && item.model_id == weapon.model_id
        }));
        assert!(!snap.items.iter().any(|item| item.container == "bag"));

        // Move it from own equipment to the warrior companion slot.
        let companion_args = [
            "1".to_string(),
            "9".to_string(),
            "101".to_string(),
            "9".to_string(),
            weapon.item_type.to_string(),
            weapon.model_id.to_string(),
            weapon.silver.to_string(),
            weapon.mushrooms.to_string(),
        ];
        let companion_args_ref: Vec<&str> =
            companion_args.iter().map(String::as_str).collect();
        let companion = dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(companion_args_ref),
        )
        .await
        .unwrap();
        assert!(companion.contains("companionequipment:"));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snap.items.iter().any(|item| {
            item.container == "warrior_companion"
                && item.slot == 8
                && item.model_id == weapon.model_id
        }));
        assert!(!snap.items.iter().any(|item| item.container == "equipment"));

        // Move back to the bag and sell it.
        let back_args = [
            "101".to_string(),
            "9".to_string(),
            "2".to_string(),
            "1".to_string(),
            weapon.item_type.to_string(),
            weapon.model_id.to_string(),
            weapon.silver.to_string(),
            weapon.mushrooms.to_string(),
        ];
        let back_args_ref: Vec<&str> =
            back_args.iter().map(String::as_str).collect();
        dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(back_args_ref),
        )
        .await
        .unwrap();
        let sell_args = [
            "2".to_string(),
            "1".to_string(),
            "3".to_string(),
            "1".to_string(),
            weapon.item_type.to_string(),
            weapon.model_id.to_string(),
            weapon.silver.to_string(),
            weapon.mushrooms.to_string(),
        ];
        let sell_args_ref: Vec<&str> =
            sell_args.iter().map(String::as_str).collect();
        dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(sell_args_ref),
        )
        .await
        .unwrap();
        let snap_after_sale = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap_after_sale.character.silver, silver_before);
        assert!(
            !snap_after_sale
                .items
                .iter()
                .any(|item| item.container == "bag"
                    || item.container == "warrior_companion")
        );

        // Stale item ident must fail.
        let stale_args = [
            "3".to_string(),
            "1".to_string(),
            "2".to_string(),
            "1".to_string(),
            "1".to_string(),
            "11".to_string(),
            "999999".to_string(),
            "0".to_string(),
        ];
        let stale_ref: Vec<&str> =
            stale_args.iter().map(String::as_str).collect();
        let stale = dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(stale_ref),
        )
        .await;
        assert!(matches!(stale, Err(GameError::BadRequest)));

        // A class-compatible shield can still not be equipped by a companion.
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        let shield = snap
            .items
            .iter()
            .find(|item| {
                item.container == "shop_weapon"
                    && item.item_type == 2
                    && ((item.model_id & 0xFFFF) / 1000) == 0
            })
            .cloned()
            .expect("shop has a warrior shield");
        let shield_shop_slot = shield.slot;
        let buy_shield = [
            "3".to_string(),
            (shield_shop_slot + 1).to_string(),
            "2".to_string(),
            "1".to_string(),
            shield.item_type.to_string(),
            shield.model_id.to_string(),
            shield.silver.to_string(),
            shield.mushrooms.to_string(),
        ];
        let buy_shield_ref: Vec<&str> =
            buy_shield.iter().map(String::as_str).collect();
        dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(buy_shield_ref),
        )
        .await
        .unwrap();
        let bad_companion = [
            "2".to_string(),
            "1".to_string(),
            "101".to_string(),
            "10".to_string(),
            shield.item_type.to_string(),
            shield.model_id.to_string(),
            shield.silver.to_string(),
            shield.mushrooms.to_string(),
        ];
        let bad_companion_ref: Vec<&str> =
            bad_companion.iter().map(String::as_str).collect();
        let bad = dispatch(
            &state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(bad_companion_ref),
        )
        .await;
        assert!(matches!(bad, Err(GameError::BadRequest)));

        // Shop refresh spends one mushroom.
        let mushrooms_before = snap_after_sale.character.mushrooms;
        dispatch(
            &state,
            session.clone(),
            "PlayerNewWares",
            CommandArguments(vec!["1"]),
        )
        .await
        .unwrap();
        let snap_after_refresh = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(
            snap_after_refresh.character.mushrooms,
            mushrooms_before - 1
        );
    }

    fn move_args(
        from_place: i64,
        from_pos: i64,
        to_place: i64,
        to_pos: i64,
        item: &ItemInstanceData,
    ) -> Vec<String> {
        vec![
            from_place.to_string(),
            from_pos.to_string(),
            to_place.to_string(),
            to_pos.to_string(),
            item.item_type.to_string(),
            item.model_id.to_string(),
            item.silver.to_string(),
            item.mushrooms.to_string(),
        ]
    }

    async fn dispatch_move(
        state: &AppState,
        session: &Session,
        args: Vec<String>,
    ) -> Result<String, GameError> {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        dispatch(
            state,
            session.clone(),
            "PlayerItemMove",
            CommandArguments(refs),
        )
        .await
    }

    async fn create_and_login(state: &AppState, name: &str) -> Session {
        use crate::commands::dispatch;
        use sf_protocol::{
            constants::{
                DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
            },
            crypto::{HASH_CONST, sha1_hash},
            wire::split_sections,
        };
        let unauth = Session {
            player_id: -1,
            world_id: state.world_id,
            session_id: DEFAULT_SESSION_ID.to_string(),
            crypto_id: DEFAULT_CRYPTO_ID.to_string(),
            crypto_key: DEFAULT_CRYPTO_KEY.to_string(),
            login_count: 1,
        };
        let create_args = vec![
            name.to_string(),
            "secret".to_string(),
            format!("{name}@example.com"),
            "1".to_string(),
            "2".to_string(),
            "1".to_string(),
            "4,303,301,4,301,6,3,3,3".to_string(),
            "0".to_string(),
            String::new(),
            "en".to_string(),
            String::new(),
        ];
        let refs: Vec<&str> = create_args.iter().map(String::as_str).collect();
        dispatch(
            state,
            unauth.clone(),
            "AccountCreate",
            CommandArguments(refs),
        )
        .await
        .unwrap();
        let pw_hash = sha1_hash(&format!("secret{HASH_CONST}"));
        let full_hash = sha1_hash(&format!("{pw_hash}1"));
        let login_args = vec![
            name.to_string(),
            full_hash,
            "1".to_string(),
            "unity3d_webplayer".to_string(),
            String::new(),
            "327000000000".to_string(),
            String::new(),
            String::new(),
            "0".to_string(),
            "2".to_string(),
        ];
        let refs: Vec<&str> = login_args.iter().map(String::as_str).collect();
        let login =
            dispatch(state, unauth, "AccountLogin", CommandArguments(refs))
                .await
                .unwrap();
        let crypto_id = split_sections(&login)
            .into_iter()
            .find_map(|(key, value)| {
                (key == "cryptoid").then(|| value.to_string())
            })
            .unwrap();
        state
            .store
            .session_by_crypto_id(state.world_id, &crypto_id)
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn blacksmith_potion_and_reward_moves() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let session = create_and_login(&state, "SmithHero").await;

        let weapon = ItemInstanceData {
            item_type: 1,
            model_id: 11,
            value1: 10,
            value2: 20,
            atr_typ1: 1,
            atr_val1: 5,
            silver: 50,
            ..Default::default()
        };
        let slot = state
            .store
            .add_reward_item(session.player_id, &weapon)
            .await
            .unwrap();
        assert_eq!(slot, 0);
        let response = dispatch_move(
            &state,
            &session,
            move_args(401, slot + 1, 2, 1, &weapon),
        )
        .await
        .unwrap();
        assert!(response.contains("backpack:"));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snap.items.iter().any(|item| {
            item.container == "bag" && item.slot == 0 && item.model_id == 11
        }));

        // Dismantle the weapon.
        dispatch_move(&state, &session, move_args(2, 1, 201, -1, &weapon))
            .await
            .unwrap();
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snap.character.metal > 0);
        let metal_after_dismantle = snap.character.metal;

        // Add a fresh socket to an item using a mushroom.
        let armor = ItemInstanceData {
            item_type: 3,
            model_id: 31,
            value1: 7,
            atr_typ1: 3,
            atr_val1: 4,
            silver: 40,
            ..Default::default()
        };
        let slot = state
            .store
            .add_reward_item(session.player_id, &armor)
            .await
            .unwrap();
        dispatch_move(&state, &session, move_args(401, slot + 1, 2, 1, &armor))
            .await
            .unwrap();
        let mushrooms_before = snap.character.mushrooms;
        dispatch_move(&state, &session, move_args(2, 1, 212, -1, &armor))
            .await
            .unwrap();
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.mushrooms, mushrooms_before - 1);
        assert!(
            snap.items
                .iter()
                .any(|item| { item.container == "bag" && item.gem_type == 1 })
        );

        // Extract a filled gem for metal.
        let gem_item = ItemInstanceData {
            item_type: 3,
            model_id: 31,
            value1: 7,
            gem_type: 10,
            gem_power: 5,
            silver: 40,
            ..Default::default()
        };
        let slot = state
            .store
            .add_reward_item(session.player_id, &gem_item)
            .await
            .unwrap();
        dispatch_move(
            &state,
            &session,
            move_args(401, slot + 1, 2, 2, &gem_item),
        )
        .await
        .unwrap();
        dispatch_move(&state, &session, move_args(2, 2, 203, -1, &gem_item))
            .await
            .unwrap();
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snap.character.metal < metal_after_dismantle + 2);
        assert!(snap.items.iter().any(|item| {
            item.container == "bag"
                && item.slot == 1
                && item.gem_type == 1
                && item.gem_power == 0
        }));

        // Use a potion via the 1/0 pseudo-destination.
        let potion = ItemInstanceData {
            item_type: 12,
            model_id: 1,
            silver: 10,
            ..Default::default()
        };
        let slot = state
            .store
            .add_reward_item(session.player_id, &potion)
            .await
            .unwrap();
        dispatch_move(
            &state,
            &session,
            move_args(401, slot + 1, 2, 3, &potion),
        )
        .await
        .unwrap();
        let response =
            dispatch_move(&state, &session, move_args(2, 3, 1, 0, &potion))
                .await
                .unwrap();
        assert!(response.contains("ownplayersavepotions:"));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.active_potions[0], 1);
        assert!(
            !snap
                .items
                .iter()
                .any(|item| { item.container == "bag" && item.slot == 2 })
        );
    }

    #[tokio::test]
    async fn buy_into_occupied_slot_swaps_items() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let session = create_and_login(&state, "SwapHero").await;
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        let first = snap
            .items
            .iter()
            .find(|item| {
                item.container == "shop_weapon"
                    && item.silver <= snap.character.silver
            })
            .cloned()
            .expect("affordable shop item");
        dispatch_move(
            &state,
            &session,
            move_args(3, first.slot + 1, 2, 1, &first),
        )
        .await
        .unwrap();
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        let second = snap
            .items
            .iter()
            .find(|item| {
                item.container == "shop_weapon"
                    && item.silver <= snap.character.silver
            })
            .cloned()
            .expect("second affordable shop item");
        let second_slot = second.slot;
        let silver_before = snap.character.silver;
        dispatch_move(
            &state,
            &session,
            move_args(3, second_slot + 1, 2, 1, &second),
        )
        .await
        .unwrap();
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, silver_before - second.silver);
        assert!(snap.items.iter().any(|item| {
            item.container == "bag"
                && item.slot == 0
                && item.model_id == second.model_id
                && item.item_type == second.item_type
        }));
        assert!(snap.items.iter().any(|item| {
            item.container == "shop_weapon"
                && item.slot == second_slot
                && item.model_id == first.model_id
                && item.item_type == first.item_type
        }));
    }

    #[tokio::test]
    async fn malformed_and_empty_moves_are_rejected_without_side_effects() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let session = create_and_login(&state, "GuardHero").await;
        let before = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();

        let bad_requests: Vec<Vec<&str>> = vec![
            // Empty bag slot moved to shop.
            vec!["2", "1", "3", "1", "1", "1", "10", "0"],
            // Empty equipment slot moved to shop.
            vec!["1", "9", "3", "1", "1", "1", "10", "0"],
            // Unknown places.
            vec!["99", "1", "2", "1", "1", "1", "10", "0"],
            vec!["2", "1", "99", "1", "1", "1", "10", "0"],
            // Slot 0 / negative / overflow positions.
            vec!["2", "0", "3", "1", "1", "1", "10", "0"],
            vec!["2", "-9223372036854775808", "3", "1", "1", "1", "10", "0"],
            vec!["2", "1", "2", "-9223372036854775808", "1", "1", "10", "0"],
            // Moving into the reward container is not allowed.
            vec!["2", "1", "401", "1", "1", "1", "10", "0"],
        ];
        for args in bad_requests {
            let result = dispatch(
                &state,
                session.clone(),
                "PlayerItemMove",
                CommandArguments(args.clone()),
            )
            .await;
            assert!(
                matches!(result, Err(GameError::BadRequest)),
                "expected BadRequest for {args:?}, got {result:?}"
            );
        }
        let after = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(before.character.silver, after.character.silver);
        assert_eq!(before.character.mushrooms, after.character.mushrooms);
        assert_eq!(before.items.len(), after.items.len());
    }
}
