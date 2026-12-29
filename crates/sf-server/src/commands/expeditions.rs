use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;
use crate::util::now_unix;

pub async fn player_start_expedition(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let expedition = args.i(0, "expedition")?;
    if !(1..=2).contains(&expedition) {
        return Err(GameError::MissingArgument("expedition"));
    }
    state
        .store
        .start_expedition(session.player_id, expedition, now_unix())
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_full(Response::new()))
}
