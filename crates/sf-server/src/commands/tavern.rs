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
