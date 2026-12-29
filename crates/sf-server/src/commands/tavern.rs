use sf_domain::{GameError, PollSnapshot, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;
use crate::util::now_unix;

pub async fn player_start_quest(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let quest = args.i(0, "quest")?;
    let skip_inv = args.i(1, "skip_inv")?;
    if !(1..=3).contains(&quest) || !(0..=1).contains(&skip_inv) {
        return Err(GameError::BadRequest);
    }
    state
        .store
        .start_quest(session.player_id, quest, now_unix())
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_full(Response::new()))
}

pub async fn player_gamble_gold(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let amount = args.i(0, "amount")?;
    if amount <= 0 {
        return Err(GameError::BadRequest);
    }
    let won = sf_store::Store::roll_shell_game_win();
    let delta = state
        .store
        .gamble_gold(session.player_id, amount, won)
        .await
        .map_err(map_store_error)?;
    let mut response = Response::new();
    response.push_raw("gamblegoldvalue", delta.to_string());
    Ok(HandlerOutput::poll_delta_with(response))
}

pub async fn player_gamble_coins(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let amount = args.i(0, "amount")?;
    if amount <= 0 {
        return Err(GameError::BadRequest);
    }
    let won = sf_store::Store::roll_shell_game_win();
    let delta = state
        .store
        .gamble_mushrooms(session.player_id, amount, won)
        .await
        .map_err(map_store_error)?;
    let mut response = Response::new();
    response.push_raw("gamblecoinvalue", delta.to_string());
    Ok(HandlerOutput::poll_delta_with(response))
}

pub async fn player_start_work(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let hours = args.i(0, "hours")?;
    if !(1..=10).contains(&hours) {
        return Err(GameError::BadRequest);
    }
    state
        .store
        .start_work(session.player_id, hours, now_unix())
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_delta())
}

pub async fn player_stop_work(
    state: &AppState,
    session: &Session,
) -> Result<HandlerOutput, GameError> {
    state
        .store
        .stop_work(session.player_id)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_delta())
}

pub async fn player_finish_work(
    state: &AppState,
    session: &Session,
) -> Result<HandlerOutput, GameError> {
    let reward = state
        .store
        .finish_work(session.player_id, now_unix())
        .await
        .map_err(map_store_error)?;
    let mut response = Response::new();
    response.push_raw("workreward", reward.to_string());
    Ok(HandlerOutput::poll_delta_with(response))
}

pub async fn player_finish_quest(
    state: &AppState,
    session: &Session,
) -> Result<HandlerOutput, GameError> {
    let result = state
        .store
        .finish_quest(session.player_id, now_unix())
        .await
        .map_err(map_store_error)?;
    let snapshot = state
        .store
        .load_poll_snapshot(session.player_id)
        .await
        .map_err(map_store_error)?;
    let response = build_fight_response(&snapshot, &result, session);
    Ok(HandlerOutput::poll_full(response))
}

fn build_fight_response(
    snap: &PollSnapshot,
    result: &sf_store::FinishQuestResult,
    session: &Session,
) -> Response {
    let mut resp = Response::new();
    let mut reward = vec![
        "1".to_string(),
        "0".to_string(),
        result.silver.to_string(),
        result.xp.to_string(),
        result.mushrooms.to_string(),
        result.honor.to_string(),
    ];
    reward.extend(std::iter::repeat_n("0".to_string(), 15));
    resp.push_raw("fightresult.battlereward", reward.join("/"));

    let c = &snap.character;
    let p = &snap.portrait;
    let monster_id = -result.monster;
    let mut f = Vec::<String>::new();
    let push = |vals: &mut Vec<String>, v: i64| vals.push(v.to_string());
    push(&mut f, 1);
    push(&mut f, 0);
    push(&mut f, 0);
    push(&mut f, result.location);
    push(&mut f, 1);
    push(&mut f, session.player_id);
    f.push(c.name.clone());
    push(&mut f, c.level);
    push(&mut f, 10000);
    push(&mut f, 10000);
    for attr in c.attributes {
        push(&mut f, attr);
    }
    for portrait_val in [
        p.mouth, p.hair, p.brows, p.eyes, p.beards, p.nose, p.ears, p.extra,
        p.horns,
    ] {
        push(&mut f, i64::from(portrait_val));
    }
    push(&mut f, p.influencer);
    push(&mut f, c.race);
    push(&mut f, c.gender);
    push(&mut f, c.class);
    for _ in 0..12 {
        push(&mut f, 0);
    }
    for _ in 0..12 {
        push(&mut f, 0);
    }
    push(&mut f, monster_id);
    push(&mut f, monster_id);
    push(&mut f, c.level);
    push(&mut f, 10000);
    push(&mut f, 10000);
    for attr in c.attributes {
        push(&mut f, attr);
    }
    push(&mut f, monster_id);
    for _ in 0..11 {
        push(&mut f, 0);
    }
    push(&mut f, 3);
    push(&mut f, -1);
    for _ in 0..23 {
        push(&mut f, 0);
    }
    resp.push_raw("fightheader.fighters", f.join("/"));
    resp.push_raw("fight.r", format!("{},0,-1000", session.player_id));
    resp.push_raw("winnerid", session.player_id.to_string());
    resp.push_raw("fightversion", "1".to_string());
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dispatch;
    use crate::config::Config;
    use crate::state::AppState;
    use sf_protocol::constants::{
        DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
    };
    use sf_protocol::crypto::{HASH_CONST, sha1_hash};
    use sf_protocol::wire::split_sections;

    async fn create_and_login(state: &AppState, name: &str) -> Session {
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
    async fn city_guard_work_flow() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let session = create_and_login(&state, "WorkHero").await;
        let initial = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(initial.character.level, 1);
        assert_eq!(initial.character.silver, 100);
        assert_eq!(initial.activity.typ, 0);
        assert_eq!(initial.tavern.tfa, 6000);

        for bad in ["0", "11", "-1"] {
            let result = dispatch(
                &state,
                session.clone(),
                "PlayerWorkStart",
                CommandArguments(vec![bad]),
            )
            .await;
            assert!(matches!(result, Err(GameError::BadRequest)));
        }
        let unchanged = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(unchanged.activity.typ, 0);

        let started = dispatch(
            &state,
            session.clone(),
            "PlayerWorkStart",
            CommandArguments(vec!["3"]),
        )
        .await
        .unwrap();
        assert!(started.contains("characterstatus:"));
        assert!(started.contains("wagesperhour:10"));
        let working = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(working.activity.typ, 1);
        assert_eq!(working.activity.sub_type, 3);
        assert_eq!(
            working.activity.busy_until - working.activity.started,
            3 * 3600
        );
        assert_eq!(working.character.silver, 100);
        assert_eq!(working.tavern.tfa, 6000);

        let busy = dispatch(
            &state,
            session.clone(),
            "PlayerWorkStart",
            CommandArguments(vec!["1"]),
        )
        .await;
        assert!(matches!(busy, Err(GameError::StillBusy)));

        let early_finish = dispatch(
            &state,
            session.clone(),
            "PlayerWorkFinished",
            CommandArguments(vec![]),
        )
        .await;
        assert!(matches!(early_finish, Err(GameError::StillBusy)));

        let stopped = dispatch(
            &state,
            session.clone(),
            "PlayerWorkStop",
            CommandArguments(vec![]),
        )
        .await
        .unwrap();
        assert!(stopped.contains("characterstatus:"));
        let idle = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(idle.activity.typ, 0);
        assert_eq!(idle.character.silver, 100);

        let stop_again = dispatch(
            &state,
            session.clone(),
            "PlayerWorkStop",
            CommandArguments(vec![]),
        )
        .await;
        assert!(matches!(stop_again, Err(GameError::NotWorking)));
        let finish_idle = dispatch(
            &state,
            session.clone(),
            "PlayerWorkFinished",
            CommandArguments(vec![]),
        )
        .await;
        assert!(matches!(finish_idle, Err(GameError::NotWorking)));

        // Seed a completed shift in the past and collect it.
        state
            .store
            .start_work(session.player_id, 2, 1_000)
            .await
            .unwrap();
        dispatch(&state, session.clone(), "Poll", CommandArguments(vec![]))
            .await
            .unwrap();
        let finished = dispatch(
            &state,
            session.clone(),
            "PlayerWorkFinished",
            CommandArguments(vec![]),
        )
        .await
        .unwrap();
        assert!(finished.contains("workreward:20"));
        assert!(finished.contains("characterstatus:"));
        assert!(finished.contains("resources:"));
        let paid = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(paid.activity.typ, 0);
        assert_eq!(paid.character.silver, 120);

        let collect_again = dispatch(
            &state,
            session.clone(),
            "PlayerWorkFinished",
            CommandArguments(vec![]),
        )
        .await;
        assert!(matches!(collect_again, Err(GameError::NotWorking)));
    }
    #[tokio::test]
    async fn shell_game_bets_persist_and_validate() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(Config {
            database: dir.path().join("test.db"),
            redirect_http: false,
            ..Config::default()
        })
        .await
        .unwrap();
        let session = create_and_login(&state, "GambleHero").await;

        // Deterministic settlement checks.
        assert_eq!(
            state
                .store
                .gamble_gold(session.player_id, 40, true)
                .await
                .unwrap(),
            40
        );
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, 140);

        assert_eq!(
            state
                .store
                .gamble_gold(session.player_id, 40, false)
                .await
                .unwrap(),
            -40
        );
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, 100);

        assert!(matches!(
            state.store.gamble_gold(session.player_id, 101, false).await,
            Err(sf_store::StoreError::Game(
                sf_domain::GameError::NotEnoughMoney
            ))
        ));
        assert!(matches!(
            state
                .store
                .gamble_gold(
                    session.player_id,
                    sf_store::MAX_GOLD_GAMBLE_SILVER + 1,
                    true
                )
                .await,
            Err(sf_store::StoreError::Game(sf_domain::GameError::BadRequest))
        ));

        assert_eq!(
            state
                .store
                .gamble_mushrooms(session.player_id, 5, true)
                .await
                .unwrap(),
            5
        );
        assert_eq!(
            state
                .store
                .gamble_mushrooms(session.player_id, 5, false)
                .await
                .unwrap(),
            -5
        );
        assert!(matches!(
            state
                .store
                .gamble_mushrooms(session.player_id, 31, false)
                .await,
            Err(sf_store::StoreError::Game(
                sf_domain::GameError::NotEnoughCoins
            ))
        ));

        // Command wiring: response carries the signed delta and updates resources.
        let gold_response = dispatch(
            &state,
            session.clone(),
            "PlayerGambleGold",
            CommandArguments(vec!["1"]),
        )
        .await
        .unwrap();
        let gold_sections = split_sections(&gold_response);
        let gold_delta = gold_sections
            .iter()
            .find_map(|(key, value)| {
                (*key == "gamblegoldvalue").then(|| value.parse::<i64>())
            })
            .expect("gamblegoldvalue section")
            .unwrap();
        assert!(matches!(gold_delta, 1 | -1));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, 100 + gold_delta);

        let coin_response = dispatch(
            &state,
            session.clone(),
            "PlayerGambleCoins",
            CommandArguments(vec!["2"]),
        )
        .await
        .unwrap();
        let coin_sections = split_sections(&coin_response);
        let coin_delta = coin_sections
            .iter()
            .find_map(|(key, value)| {
                (*key == "gamblecoinvalue").then(|| value.parse::<i64>())
            })
            .expect("gamblecoinvalue section")
            .unwrap();
        assert!(matches!(coin_delta, 2 | -2));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.mushrooms, 30 + coin_delta);

        let before_invalid = snap.clone();
        assert!(matches!(
            dispatch(
                &state,
                session.clone(),
                "PlayerGambleGold",
                CommandArguments(vec!["0"]),
            )
            .await,
            Err(GameError::BadRequest)
        ));
        assert!(matches!(
            dispatch(
                &state,
                session.clone(),
                "PlayerGambleCoins",
                CommandArguments(vec!["-2"]),
            )
            .await,
            Err(GameError::BadRequest)
        ));
        let too_many = (snap.character.mushrooms + 1).to_string();
        assert!(matches!(
            dispatch(
                &state,
                session.clone(),
                "PlayerGambleCoins",
                CommandArguments(vec![too_many.as_str()]),
            )
            .await,
            Err(GameError::NotEnoughCoins)
        ));
        let snap = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(snap.character.silver, before_invalid.character.silver);
        assert_eq!(
            snap.character.mushrooms,
            before_invalid.character.mushrooms
        );
    }
}
