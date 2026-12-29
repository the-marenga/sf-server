use std::fmt::Write;

use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;

pub async fn player_get_hof(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let rank_arg = args.opt_i(0).unwrap_or_default();
    let name = args.s(1, "name or rank").unwrap_or("");
    let pre = args.opt_i(2).unwrap_or_default();
    let post = args.opt_i(3).unwrap_or_default();

    let entries = if rank_arg >= 1 {
        let offset = (rank_arg - pre).max(1) - 1;
        let limit = (pre + post).clamp(1, 30);
        state
            .store
            .player_hof_page(session.world_id, offset, limit)
            .await
            .map_err(map_store_error)?
    } else {
        state
            .store
            .player_hof_by_name(session.world_id, name)
            .await
            .map_err(map_store_error)?
    };
    let mut value = String::new();
    for entry in entries {
        let _ = write!(
            value,
            "{},{},{},{},{},{};",
            entry.rank,
            entry.name,
            entry.guild,
            entry.level,
            entry.honor,
            entry.class
        );
    }
    let mut resp = Response::new();
    resp.push_raw("Ranklistplayer.r", value);
    Ok(HandlerOutput::simple(resp))
}

pub async fn group_get_hof(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let rank_arg = args.opt_i(0).unwrap_or_default();
    let pre = args.opt_i(2).unwrap_or_default();
    let post = args.opt_i(3).unwrap_or_default();
    let rank = if rank_arg >= 1 { rank_arg } else { 1 };
    let offset = if pre < 0 { 0 } else { (rank - pre - 1).max(0) };
    let limit = if pre < 0 {
        post.max(1)
    } else {
        (pre + post).max(1)
    }
    .min(31);
    let (max_rank, entries) = state
        .store
        .group_hof(session.world_id, offset, limit)
        .await
        .map_err(map_store_error)?;
    let mut value = String::new();
    for entry in entries {
        let _ = write!(
            value,
            "{},{},{},{},{},{};",
            entry.rank,
            entry.name,
            entry.leader,
            entry.member_count,
            entry.honor,
            i64::from(entry.attacking)
        );
    }
    let mut resp = Response::new();
    resp.push_raw("maxrankgroup", max_rank.to_string());
    resp.push_raw("ranklistgroup.r", value);
    Ok(HandlerOutput::simple(resp))
}
