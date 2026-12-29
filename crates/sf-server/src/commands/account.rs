use sf_data::{
    Portrait, is_invalid_name, is_valid_class, is_valid_gender, is_valid_race,
};
use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::crypto::{HASH_CONST, sha1_hash};
use sf_protocol::wire::Response;
use sf_store::{NewCharacter, random_crypto_key};

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::poll;
use crate::state::AppState;
use crate::util::{language_name, now_unix};

pub async fn account_check(
    state: &AppState,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let name = args.s(0, "name")?;
    if is_invalid_name(name) {
        return Err(GameError::InvalidName);
    }
    let exists = state
        .store
        .name_exists(state.world_id, name)
        .await
        .map_err(map_store_error)?;
    if exists {
        return Err(GameError::CharacterExists);
    }
    Ok(HandlerOutput::simple(
        poll::header::server_version_response(),
    ))
}

pub async fn account_create(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let name = args.s(0, "name")?;
    let password = args.s(1, "password")?;
    let mail = args.s(2, "mail")?;
    let gender = args.i(3, "gender")?;
    let race = args.i(4, "race")?;
    let class = args.i(5, "class")?;
    let portrait = args.s(6, "portrait")?;

    if is_invalid_name(name) {
        return Err(GameError::InvalidName);
    }
    if !is_valid_gender(gender)
        || !is_valid_race(race)
        || !is_valid_class(class)
    {
        return Err(GameError::BadRequest);
    }
    let portrait = Portrait::parse(portrait).ok_or(GameError::BadRequest)?;
    let pw_hash = sha1_hash(&format!("{password}{HASH_CONST}"));
    let crypto_key = random_crypto_key();
    state
        .store
        .create_character(NewCharacter {
            world_id: session.world_id,
            name: name.to_string(),
            mail: mail.to_string(),
            pw_hash,
            class,
            race,
            gender,
            crypto_key,
            portrait,
        })
        .await
        .map_err(map_store_error)?;

    let mut resp = Response::new();
    resp.push_raw("tracking.s", "signup");
    Ok(HandlerOutput::simple(resp))
}

pub async fn account_login(
    state: &AppState,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let name = args.s(0, "name")?;
    let full_hash = args.s(1, "password hash")?;
    let login_count = args.i(2, "login count")?;

    let record = state
        .store
        .find_login(state.world_id, name)
        .await
        .map_err(map_store_error)?
        .ok_or(GameError::WrongPassword)?;
    let correct = sha1_hash(&format!("{}{login_count}", record.pw_hash));
    if correct != full_hash {
        return Err(GameError::WrongPassword);
    }
    let session = state
        .store
        .create_session(&record)
        .await
        .map_err(map_store_error)?;
    let _ = state
        .store
        .refresh_arena(session.player_id, state.world_id, now_unix())
        .await
        .map_err(map_store_error)?;
    state
        .store
        .ensure_shops(session.player_id)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput {
        response: Response::new(),
        new_session: Some(session),
        poll: super::PollMode::Full,
        tracking: Some("accountlogin"),
    })
}

pub async fn account_delete(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let name = args.s(0, "account name")?;
    let full_hash = args.s(1, "pw hash")?;
    let login_count = args.i(2, "login count")?;
    let _mail = args.s(3, "account mail").unwrap_or_default();
    let Some(record) = state
        .store
        .find_login(state.world_id, name)
        .await
        .map_err(map_store_error)?
    else {
        return Ok(HandlerOutput::success());
    };
    let correct = sha1_hash(&format!("{}{login_count}", record.pw_hash));
    if correct != full_hash {
        return Err(GameError::WrongPassword);
    }
    state
        .store
        .delete_character(record.id)
        .await
        .map_err(map_store_error)?;
    state.poll_cache.clear(&session.session_id);
    Ok(HandlerOutput::success())
}

pub async fn account_set_language(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    if let Ok(code) = args.s(0, "language") {
        let lang = language_name(code);
        state
            .store
            .update_settings(session.player_id, Some(&lang), None)
            .await
            .map_err(map_store_error)?;
    }
    Ok(HandlerOutput::success())
}

pub async fn user_settings_update(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let id = args.i(0, "setting id")?;
    let value = args.s(1, "value")?;
    match id {
        1 => {
            let lang = language_name(value);
            state
                .store
                .update_settings(session.player_id, Some(&lang), None)
                .await
                .map_err(map_store_error)?;
        }
        5 => {
            state
                .store
                .update_settings(session.player_id, None, Some(value))
                .await
                .map_err(map_store_error)?;
        }
        _ => {}
    }
    Ok(HandlerOutput::success())
}
