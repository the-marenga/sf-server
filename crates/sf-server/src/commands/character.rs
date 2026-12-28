use sf_data::{Portrait, is_valid_gender, is_valid_race};
use sf_domain::{GameError, Session, from_sf_string};
use sf_protocol::{command::CommandArguments, wire::Response};

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::{state::AppState, util::now_unix};

pub async fn player_tutorial(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let status = args.i(0, "tutorial status")?;
    if !(0..=0x0fff_ffff).contains(&status) {
        return Err(GameError::BadRequest);
    }
    state
        .store
        .set_tutorial(session.player_id, status)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::success())
}

pub async fn player_set_description(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let description = from_sf_string(args.s(0, "description")?);
    state
        .store
        .set_description(session.player_id, &description)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_full(Response::new()))
}

pub async fn player_set_face(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let race = args.i(0, "race")?;
    let gender = args.i(1, "gender")?;
    if !is_valid_race(race) || !is_valid_gender(gender) {
        return Err(GameError::BadRequest);
    }
    let portrait = args.s(2, "portrait")?;
    let portrait = Portrait::parse(portrait).ok_or(GameError::BadRequest)?;
    state
        .store
        .set_face(session.player_id, race, gender, &portrait)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_full(Response::new()))
}

pub async fn player_mount_buy(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let mount = args.i(0, "mount")?;
    if !(0..=4).contains(&mount) {
        return Err(GameError::BadRequest);
    }
    state
        .store
        .buy_mount(session.player_id, mount, now_unix())
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_full(Response::new()))
}
