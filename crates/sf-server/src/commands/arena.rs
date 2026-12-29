use std::sync::atomic::{AtomicU64, Ordering};

use sf_domain::combat::{
    BattleAction, BattleReport, Fighter, fighter_from_snapshot, simulate_battle,
};
use sf_domain::{GameError, PollSnapshot, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;
use sf_store::ArenaFightUpdate;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;
use crate::util::now_unix;

pub const ARENA_COOLDOWN_SECS: i64 = 10 * 60;

static FIGHT_SEED: AtomicU64 = AtomicU64::new(0x51F0_2F1B_D3A7_9C45);

pub async fn player_arena_enemy(
    state: &AppState,
    session: &Session,
) -> Result<HandlerOutput, GameError> {
    let arena = state
        .store
        .refresh_arena(session.player_id, session.world_id, now_unix())
        .await
        .map_err(map_store_error)?;
    let mut resp = Response::new();
    resp.push(&crate::poll::arena::ArenaSection::from_data(&arena, 1));
    Ok(HandlerOutput::simple(resp))
}

pub async fn player_arena_fight(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let name = args.s(0, "enemy name")?;
    let use_mushroom = args.opt_i(1).unwrap_or_default() != 0;
    let now = now_unix();

    let mut player_snap = state
        .store
        .load_poll_snapshot(session.player_id)
        .await
        .map_err(map_store_error)?;
    if player_snap.arena.enemy_ids.iter().all(|id| *id == 0) {
        state
            .store
            .refresh_arena(session.player_id, session.world_id, now)
            .await
            .map_err(map_store_error)?;
        player_snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .map_err(map_store_error)?;
    }

    let opponent_id = state
        .store
        .character_id_by_ident(session.world_id, name)
        .await
        .map_err(map_store_error)?
        .ok_or(GameError::BadRequest)?;
    if opponent_id == session.player_id
        || !player_snap.arena.enemy_ids.contains(&opponent_id)
    {
        return Err(GameError::BadRequest);
    }

    let waiting = now < player_snap.arena.next_free_fight;
    if waiting && !use_mushroom {
        return Err(GameError::StillBusy);
    }
    if waiting && use_mushroom && player_snap.character.mushrooms < 1 {
        return Err(GameError::NotEnoughMoney);
    }

    let opponent_snap = state
        .store
        .load_poll_snapshot(opponent_id)
        .await
        .map_err(map_store_error)?;

    let player_fighter = fighter_from_snapshot(&player_snap);
    let opponent_fighter = fighter_from_snapshot(&opponent_snap);

    let seed = fight_seed(session.player_id, opponent_id, now, use_mushroom);
    let report = simulate_battle(
        std::slice::from_ref(&player_fighter),
        std::slice::from_ref(&opponent_fighter),
        seed,
        true,
    );
    let won = report.left_won;

    let increment_fights_for_xp = player_snap.arena.fights_for_xp < 10;
    let opponent_level = opponent_snap.character.level.max(1);
    let (silver_change, xp_change, honor_change) = if won {
        let xp = if increment_fights_for_xp {
            25 + opponent_level * 15
        } else {
            0
        };
        let silver = 10 + opponent_level * 10;
        let honor_diff =
            opponent_snap.character.honor - player_snap.character.honor;
        let honor = (15 + honor_diff / 50).clamp(5, 60);
        (silver, xp, honor)
    } else {
        let level = player_snap.character.level.max(1);
        let loss = (5 + level / 2).clamp(1, 50);
        (0, 0, -loss)
    };

    let applied = state
        .store
        .apply_arena_fight(&ArenaFightUpdate {
            world_id: session.world_id,
            player_id: session.player_id,
            opponent_id,
            silver_change,
            xp_change,
            honor_change,
            opponent_honor_change: -honor_change,
            use_mushroom,
            now,
            next_free_fight: now + ARENA_COOLDOWN_SECS,
            increment_fights_for_xp,
        })
        .await
        .map_err(map_store_error)?;

    let response = build_arena_fight_response(
        &player_snap, &opponent_snap, &player_fighter, &opponent_fighter,
        &report, won, &applied,
    );
    Ok(HandlerOutput::poll_full(response))
}

fn fight_seed(
    player_id: i64,
    opponent_id: i64,
    now: i64,
    use_mushroom: bool,
) -> u64 {
    let counter = FIGHT_SEED.fetch_add(1, Ordering::Relaxed);
    (now as u64).rotate_left(17)
        ^ (player_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (opponent_id as u64).rotate_left(29)
        ^ u64::from(use_mushroom)
        ^ counter
}

fn push_fighter_record(
    out: &mut Vec<String>,
    snap: &PollSnapshot,
    fighter: &Fighter,
    first: bool,
) {
    let c = &snap.character;
    let p = &snap.portrait;
    if first {
        out.push("0".to_string());
        out.push("0".to_string());
        out.push("0".to_string());
        out.push("0".to_string());
        out.push("1".to_string());
    } else {
        for _ in 0..5 {
            out.push("0".to_string());
        }
    }
    out.push(fighter.id.to_string());
    out.push(c.name.clone());
    out.push(fighter.level.to_string());
    let life = fighter.max_health.ceil().max(1.0) as u64;
    out.push(life.to_string());
    out.push(life.to_string());
    for attr in fighter.attributes {
        out.push(attr.to_string());
    }
    for value in [
        p.mouth, p.hair, p.brows, p.eyes, p.beards, p.nose, p.ears, p.extra,
        p.horns,
    ] {
        out.push(value.to_string());
    }
    out.push(p.influencer.to_string());
    out.push(c.race.to_string());
    out.push(c.gender.to_string());
    out.push(fighter.class.to_db().to_string());
    for _ in 0..19 {
        out.push("0".to_string());
    }
}

fn push_fight_header(
    resp: &mut Response,
    player_snap: &PollSnapshot,
    opponent_snap: &PollSnapshot,
    player: &Fighter,
    opponent: &Fighter,
) {
    let mut values = Vec::with_capacity(99);
    push_fighter_record(&mut values, player_snap, player, true);
    push_fighter_record(&mut values, opponent_snap, opponent, false);
    for _ in 0..5 {
        values.push("0".to_string());
    }
    resp.push_raw("fightheader.fighters", values.join("/"));
}

fn action_values(action: &BattleAction) -> [String; 9] {
    [
        action.acting_id.to_string(),
        action.actor_state.to_wire().to_string(),
        action.action.to_wire().to_string(),
        action.outcome.to_wire().to_string(),
        action.defender_state.to_wire().to_string(),
        action.actor_life.to_string(),
        action.target_life.to_string(),
        "0".to_string(),
        "0".to_string(),
    ]
}

fn push_fight_log(resp: &mut Response, report: &BattleReport) {
    let mut values = Vec::new();
    for duel in &report.duels {
        for action in &duel.actions {
            values.extend(action_values(action));
        }
    }
    if values.is_empty() {
        let winner_id = report
            .duels
            .first()
            .and_then(|duel| duel.actions.last())
            .map_or(1, |action| action.acting_id);
        values.extend([
            winner_id.to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
            "0".to_string(),
        ]);
    }
    resp.push_raw("fight.r", format!("{}/", values.join("/")));
}

fn fight_result_value(
    won: bool,
    applied: &sf_store::ArenaFightApplied,
) -> String {
    let mut values = vec![
        if won {
            "1".to_string()
        } else {
            "0".to_string()
        },
        "0".to_string(),
        applied.silver_change.to_string(),
        applied.xp_change.to_string(),
        "0".to_string(),
        applied.honor_change.to_string(),
        "0".to_string(),
        applied.rank_pre.to_string(),
        applied.rank_post.to_string(),
    ];
    values.extend(std::iter::repeat_n("0".to_string(), 12));
    values.join("/")
}

fn build_arena_fight_response(
    player_snap: &PollSnapshot,
    opponent_snap: &PollSnapshot,
    player: &Fighter,
    opponent: &Fighter,
    report: &BattleReport,
    won: bool,
    applied: &sf_store::ArenaFightApplied,
) -> Response {
    let mut resp = Response::new();
    let result = fight_result_value(won, applied);
    resp.push_raw("fightresult.battlereward", result);
    resp.push_raw(
        "battlerewarditem",
        std::iter::repeat_n("0", 19).collect::<Vec<_>>().join("/"),
    );
    push_fight_header(&mut resp, player_snap, opponent_snap, player, opponent);
    resp.push_raw(
        "fightequipment",
        std::iter::repeat_n("0", 20).collect::<Vec<_>>().join("/"),
    );
    resp.push_raw("fightdecoration", "0/0/0/0");
    resp.push_raw(
        "externaltoolequipment",
        std::iter::repeat_n("0", 8).collect::<Vec<_>>().join("/"),
    );
    push_fight_log(&mut resp, report);
    let winner_id = if won {
        player_snap.character.id
    } else {
        opponent_snap.character.id
    };
    resp.push_raw("winnerid", winner_id.to_string());
    resp.push_raw("fightversion", "2".to_string());
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_domain::combat::simulate_battle;

    fn snap(id: i64, name: &str, class: i64, level: i64) -> PollSnapshot {
        let mut snap = PollSnapshot::default();
        snap.character.id = id;
        snap.character.name = name.to_string();
        snap.character.class = class;
        snap.character.level = level;
        snap.character.attributes = [10, 10, 10, 10, 10];
        snap
    }

    #[test]
    fn fighter_header_has_official_record_sizes() {
        let a = snap(1, "A", 1, 1);
        let b = snap(2, "B", 2, 1);
        let fa = fighter_from_snapshot(&a);
        let fb = fighter_from_snapshot(&b);
        let mut values = Vec::new();
        push_fighter_record(&mut values, &a, &fa, true);
        push_fighter_record(&mut values, &b, &fb, false);
        for _ in 0..5 {
            values.push("0".to_string());
        }
        assert_eq!(values.len(), 47 + 47 + 5);

        let report = simulate_battle(&[fa], &[fb], 9, true);
        let applied = sf_store::ArenaFightApplied {
            rank_pre: 1,
            rank_post: 1,
            silver_change: 10,
            xp_change: 20,
            honor_change: 5,
            level: 1,
            experience: 20,
            mushrooms_spent: 0,
        };
        let mut resp = Response::new();
        push_fight_log(&mut resp, &report);
        resp.push_raw(
            "fightresult.battlereward",
            fight_result_value(true, &applied),
        );
        let body = resp.finish();
        let fight = body
            .split('&')
            .find_map(|part| part.strip_prefix("fight.r:"))
            .unwrap();
        assert!(fight.ends_with('/'));
        assert_eq!((fight.split('/').count() - 1) % 9, 0);
        let result = body
            .split('&')
            .find_map(|part| part.strip_prefix("fightresult.battlereward:"))
            .unwrap();
        assert_eq!(result.split('/').count(), 21);
        assert_eq!(result.split('/').next(), Some("1"));
        assert_eq!(result.split('/').nth(7), Some("1"));
    }

    #[tokio::test]
    async fn arena_fight_flow_end_to_end() {
        use crate::commands::dispatch;
        use crate::config::Config;
        use sf_protocol::constants::{
            DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
        };
        use sf_protocol::crypto::{HASH_CONST, sha1_hash};
        use sf_protocol::wire::split_sections;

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
                "ArenaHero", "secret", "arena@example.com", "1", "2", "13",
                "4,303,301,4,301,6,3,3,3", "0", "", "en", "",
            ]),
        )
        .await
        .unwrap();

        dispatch(
            &state,
            unauth.clone(),
            "AccountCreate",
            CommandArguments(vec![
                "ArenaRival", "secret2", "rival@example.com", "1", "2", "1",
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
                "ArenaHero", &full_hash, "1", "unity3d_webplayer", "",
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

        let arena_response = dispatch(
            &state,
            session.clone(),
            "PlayerArenaEnemy",
            CommandArguments(vec![""]),
        )
        .await
        .unwrap();
        let arena_value = split_sections(&arena_response)
            .into_iter()
            .find_map(|(key, value)| (key == "arena").then_some(value))
            .expect("arena section");
        let arena_fields: Vec<&str> = arena_value.split('/').collect();
        assert_eq!(arena_fields.len(), 7);
        assert_ne!(arena_fields[2], "0");
        let enemy_id = arena_fields[2].to_string();
        let arena_response2 = dispatch(
            &state,
            session.clone(),
            "PlayerArenaEnemy",
            CommandArguments(vec![""]),
        )
        .await
        .unwrap();
        let arena_value2 = split_sections(&arena_response2)
            .into_iter()
            .find_map(|(key, value)| (key == "arena").then_some(value))
            .expect("arena section");
        assert_eq!(arena_value2, arena_value);

        let look = dispatch(
            &state,
            session.clone(),
            "PlayerLookAt",
            CommandArguments(vec![&enemy_id]),
        )
        .await
        .unwrap();
        assert!(look.contains("otherplayersavecharacter:"));
        assert!(look.contains("otherplayersaveequipment:"));
        assert!(look.contains("otherplayersavepotions:"));
        let look_sections = split_sections(&look);
        let look_section = |name: &str| {
            look_sections
                .iter()
                .find_map(|(key, value)| (*key == name).then_some(*value))
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        assert_eq!(
            look_section("otherplayersaveequipment").split('/').count(),
            190
        );
        assert_eq!(look_section("otherplayername.r"), "ArenaRival");
        assert!(
            look_sections
                .iter()
                .any(|(key, _)| *key == "otherdescription.s")
        );
        let enemy_name = split_sections(&look)
            .into_iter()
            .find_map(|(key, value)| {
                (key == "otherplayername.r").then(|| value.to_string())
            })
            .expect("other player name");

        let fight = dispatch(
            &state,
            session.clone(),
            "PlayerArenaFight",
            CommandArguments(vec![&enemy_name, "0"]),
        )
        .await
        .unwrap();
        let sections = split_sections(&fight);
        let section = |name: &str| {
            sections
                .iter()
                .find_map(|(key, value)| (*key == name).then_some(*value))
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        assert_eq!(
            section("fightheader.fighters").split('/').count(),
            47 + 47 + 5
        );
        let fight_log = section("fight.r");
        assert!(fight_log.ends_with('/'));
        assert_eq!((fight_log.split('/').count() - 1) % 9, 0);
        assert_eq!(section("fightversion"), "2");
        assert!(!section("winnerid").is_empty());
        let result_fields: Vec<&str> =
            section("fightresult.battlereward").split('/').collect();
        assert_eq!(result_fields.len(), 21);
        assert!(matches!(result_fields[0], "0" | "1"));
        assert_eq!(result_fields[7], "1");
        assert!(matches!(result_fields[8], "1" | "2"));
        let arena_after = section("arena");
        let arena_after_fields: Vec<&str> = arena_after.split('/').collect();
        assert_ne!(arena_after_fields[0], "0");
        assert_eq!(arena_after_fields[1], "1");

        let snapshot_before = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert!(snapshot_before.arena.next_free_fight > 0);
        assert_eq!(snapshot_before.arena.fights_for_xp, 1);

        let blocked = dispatch(
            &state,
            session.clone(),
            "PlayerArenaFight",
            CommandArguments(vec![&enemy_name, "0"]),
        )
        .await;
        assert!(matches!(blocked, Err(GameError::StillBusy)));

        let mushrooms_before = snapshot_before.character.mushrooms;
        dispatch(
            &state,
            session.clone(),
            "PlayerArenaFight",
            CommandArguments(vec![&enemy_name, "1"]),
        )
        .await
        .unwrap();
        let snapshot_after = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snapshot_after.character.mushrooms, mushrooms_before - 1);
        assert_eq!(snapshot_after.arena.fights_for_xp, 2);
        let refreshed = dispatch(
            &state,
            session.clone(),
            "PlayerArenaEnemy",
            CommandArguments(vec![""]),
        )
        .await
        .unwrap();
        let refreshed_sections = split_sections(&refreshed);
        let refreshed_arena = refreshed_sections
            .iter()
            .find_map(|(key, value)| (*key == "arena").then_some(*value))
            .expect("arena section");
        let refreshed_fields: Vec<&str> = refreshed_arena.split('/').collect();
        assert_eq!(refreshed_fields.len(), 7);
        assert_ne!(refreshed_fields[2], "0");
        assert_eq!(refreshed_sections.len(), 1);
    }
}
