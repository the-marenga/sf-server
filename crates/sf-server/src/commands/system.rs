use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::constants::{
    PREREGISTER_END, PREREGISTER_START, SERVER_VERSION, TIMEZONE,
};
use sf_protocol::wire::Response;
use sf_store::random_session_token;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;
use crate::util::now_unix;

pub async fn get_server_version(
    state: &AppState,
    session: &Session,
) -> Result<HandlerOutput, GameError> {
    let (characters, guilds) = state
        .store
        .world_counts(session.world_id)
        .await
        .map_err(map_store_error)?;
    let mut resp = Response::new();
    resp.push_raw("serverversion", SERVER_VERSION.to_string());
    resp.push_raw(
        "preregister",
        format!("{PREREGISTER_START}/{PREREGISTER_END}/{TIMEZONE}"),
    );
    resp.push_raw("timestamp", now_unix().to_string());
    resp.push_raw("rankmaxplayer", characters.to_string());
    resp.push_raw("rankmaxgroup", guilds.to_string());
    resp.push_raw("country", "DE");
    Ok(HandlerOutput::simple(resp))
}

pub fn helpshift_token() -> HandlerOutput {
    let mut resp = Response::new();
    resp.push_raw(
        "helpshiftauthtoken", "+eZGNZyCPfOiaufZXr/WpzaaCNHEKMmcT7GRJOGWJAU=",
    );
    HandlerOutput::simple(resp)
}

pub fn twitch_token() -> HandlerOutput {
    let mut resp = Response::new();
    let token = random_session_token();
    let expires = now_unix() + 60 * 60 * 24 * 7;
    resp.push_raw("twitchtoken.r", format!("{token}/{expires}"));
    HandlerOutput::simple(resp)
}

pub fn pending_reward_view(
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let _id = args.i(0, "msg_id")?;
    let mut values = Vec::new();
    for v in 1..=6 {
        values.push(v.to_string());
        values.push("999".to_string());
    }
    let mut resp = Response::new();
    resp.push_raw("pendingrewardressources", values.join("/"));
    resp.push_raw("pendingreward.item(0)", "");
    Ok(HandlerOutput::simple(resp))
}
