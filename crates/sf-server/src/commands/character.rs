use sf_data::{Portrait, is_valid_gender, is_valid_race};
use sf_domain::{GameError, Session, from_sf_string};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::state::AppState;
use crate::util::now_unix;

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

pub async fn player_attribute_increase(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let attribute = args.i(0, "attribute")?;
    if !(1..=5).contains(&attribute) {
        return Err(GameError::BadRequest);
    }
    // The official client sends a second argument (currently always 0), but
    // the server computes the increment and price authoritatively.
    state
        .store
        .buy_attribute(session.player_id, attribute)
        .await
        .map_err(map_store_error)?;
    Ok(HandlerOutput::poll_delta())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dispatch;
    use crate::state::AppState;
    use crate::test_support::{create_and_login, test_config};

    async fn increase(
        state: &AppState,
        session: &Session,
        attribute: &str,
        extra: &str,
    ) -> Result<String, GameError> {
        dispatch(
            state,
            session.clone(),
            "PlayerAttributIncrease",
            CommandArguments(vec![attribute, extra]),
        )
        .await
    }

    #[tokio::test]
    async fn attribute_purchase_flow_and_validation() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(test_config(dir.path())).await.unwrap();
        let session = create_and_login(&state, "AttrHero").await;
        let before = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(before.character.attributes, [3, 6, 8, 2, 4]);
        assert_eq!(before.character.attribute_times_bought, [0; 5]);
        assert_eq!(before.character.silver, 100);

        // Match the official client payload shape: `attribute/0`.
        let response = increase(&state, &session, "1", "0").await.unwrap();
        assert!(response.contains("ownplayersavecharacter:"));
        assert!(response.contains("resources:"));
        let after = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(after.character.attributes, [4, 6, 8, 2, 4]);
        assert_eq!(after.character.attribute_times_bought, [1, 0, 0, 0, 0]);
        assert_eq!(after.character.silver, 75);

        // Second point on the same attribute costs 30.
        increase(&state, &session, "1", "5").await.unwrap();
        let after = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(after.character.attributes, [5, 6, 8, 2, 4]);
        assert_eq!(after.character.attribute_times_bought, [2, 0, 0, 0, 0]);
        assert_eq!(after.character.silver, 45);

        // First point on a different attribute costs 25 again.
        increase(&state, &session, "2", "0").await.unwrap();
        let after = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(after.character.attributes, [5, 7, 8, 2, 4]);
        assert_eq!(after.character.attribute_times_bought, [2, 1, 0, 0, 0]);
        assert_eq!(after.character.silver, 20);

        // Next strength point costs 35; only 20 silver remains.
        let denied = increase(&state, &session, "1", "0").await;
        assert!(matches!(denied, Err(GameError::NotEnoughMoney)));

        for attribute in ["0", "6", "-1"] {
            let result = increase(&state, &session, attribute, "0").await;
            assert!(
                matches!(result, Err(GameError::BadRequest)),
                "expected BadRequest for {attribute}, got {result:?}"
            );
        }

        let unchanged = state
            .store
            .load_poll_snapshot(session.player_id)
            .await
            .unwrap();
        assert_eq!(unchanged.character.attributes, [5, 7, 8, 2, 4]);
        assert_eq!(unchanged.character.attribute_times_bought, [2, 1, 0, 0, 0]);
        assert_eq!(unchanged.character.silver, 20);
    }
}
