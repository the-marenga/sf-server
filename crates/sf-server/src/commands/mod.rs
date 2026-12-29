pub mod account;
pub mod arena;
pub mod character;
pub mod expeditions;
pub mod hall_of_fame;
pub mod items;
pub mod social;
pub mod system;
pub mod tavern;

use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::Response;
use sf_store::StoreError;

use crate::poll;
use crate::state::AppState;
use crate::util::now_unix;

pub struct HandlerOutput {
    pub response: Response,
    pub new_session: Option<Session>,
    pub poll: PollMode,
    pub tracking: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollMode {
    None,
    Full,
    Delta,
}

impl HandlerOutput {
    pub fn simple(response: Response) -> Self {
        Self {
            response,
            new_session: None,
            poll: PollMode::None,
            tracking: None,
        }
    }

    pub fn success() -> Self {
        Self::simple(Response::new())
    }

    pub fn poll_full(response: Response) -> Self {
        Self {
            response,
            new_session: None,
            poll: PollMode::Full,
            tracking: None,
        }
    }

    pub fn poll_delta() -> Self {
        Self::poll_delta_with(Response::new())
    }

    pub fn poll_delta_with(response: Response) -> Self {
        Self {
            response,
            new_session: None,
            poll: PollMode::Delta,
            tracking: None,
        }
    }
}

pub fn map_store_error(error: StoreError) -> GameError {
    match error {
        StoreError::CharacterExists => GameError::CharacterExists,
        StoreError::NotEnoughMoney => GameError::NotEnoughMoney,
        StoreError::NotEnoughCoins => GameError::NotEnoughCoins,
        StoreError::StillBusy => GameError::StillBusy,
        StoreError::NotWorking => GameError::NotWorking,
        StoreError::BadRequest => GameError::BadRequest,
        StoreError::NotFound => GameError::InvalidAuth,
        other => {
            tracing::error!("internal store error: {other}");
            GameError::Internal
        }
    }
}

pub trait ArgsExt<'a> {
    fn s(&self, pos: usize, name: &'static str) -> Result<&'a str, GameError>;
    fn i(&self, pos: usize, name: &'static str) -> Result<i64, GameError>;
    fn opt_i(&self, pos: usize) -> Option<i64>;
}

impl<'a> ArgsExt<'a> for CommandArguments<'a> {
    fn s(&self, pos: usize, name: &'static str) -> Result<&'a str, GameError> {
        self.0
            .get(pos)
            .copied()
            .ok_or(GameError::MissingArgument(name))
    }

    fn i(&self, pos: usize, name: &'static str) -> Result<i64, GameError> {
        self.s(pos, name)?
            .parse()
            .map_err(|_| GameError::MissingArgument(name))
    }

    fn opt_i(&self, pos: usize) -> Option<i64> {
        self.0.get(pos).and_then(|v| v.parse().ok())
    }
}

enum Command {
    GetServerVersion,
    Poll,
    AccountCheck,
    AccountCreate,
    AccountLogin,
    AccountDelete,
    AccountSetLanguage,
    UserSettingsUpdate,
    PlayerTutorialStatus,
    PlayerSetDescription,
    PlayerSetFace,
    PlayerMountBuy,
    PlayerAttributeIncrease,
    PlayerAdventureStart,
    PlayerAdventureFinished,
    PlayerWorkStart,
    PlayerWorkStop,
    PlayerWorkFinished,
    PlayerGambleGold,
    PlayerGambleCoins,
    PlayerArenaEnemy,
    PlayerArenaFight,
    PlayerLookAt,
    PlayerItemMove,
    PlayerNewWares,
    ExpeditionStart,
    PlayerGetHallOfFame,
    GroupGetHallOfFame,
    PlayerPollScrapbook,
    PlayerHelpshiftAuthtoken,
    PlayerTwitchAuthtoken,
    PendingRewardView,
}

impl Command {
    fn parse(name: &str) -> Result<Self, GameError> {
        Ok(match name {
            "getserverversion" => Self::GetServerVersion,
            "Poll" => Self::Poll,
            "AccountCheck" => Self::AccountCheck,
            "AccountCreate" => Self::AccountCreate,
            "AccountLogin" => Self::AccountLogin,
            "AccountDelete" => Self::AccountDelete,
            "AccountSetLanguage" => Self::AccountSetLanguage,
            "UserSettingsUpdate" => Self::UserSettingsUpdate,
            "PlayerTutorialStatus" => Self::PlayerTutorialStatus,
            "PlayerSetDescription" => Self::PlayerSetDescription,
            "PlayerSetFace" => Self::PlayerSetFace,
            "PlayerMountBuy" => Self::PlayerMountBuy,
            "PlayerAttributIncrease" => Self::PlayerAttributeIncrease,
            "PlayerAdventureStart" => Self::PlayerAdventureStart,
            "PlayerAdventureFinished" => Self::PlayerAdventureFinished,
            "PlayerWorkStart" => Self::PlayerWorkStart,
            "PlayerWorkStop" => Self::PlayerWorkStop,
            "PlayerWorkFinished" => Self::PlayerWorkFinished,
            "PlayerGambleGold" => Self::PlayerGambleGold,
            "PlayerGambleCoins" => Self::PlayerGambleCoins,
            "PlayerArenaEnemy" => Self::PlayerArenaEnemy,
            "PlayerArenaFight" => Self::PlayerArenaFight,
            "PlayerLookAt" => Self::PlayerLookAt,
            "PlayerItemMove" => Self::PlayerItemMove,
            "PlayerNewWares" => Self::PlayerNewWares,
            "ExpeditionStart" => Self::ExpeditionStart,
            "PlayerGetHallOfFame" => Self::PlayerGetHallOfFame,
            "GroupGetHallOfFame" => Self::GroupGetHallOfFame,
            "PlayerPollScrapbook" => Self::PlayerPollScrapbook,
            "PlayerHelpshiftAuthtoken" => Self::PlayerHelpshiftAuthtoken,
            "PlayerTwitchAuthtoken" => Self::PlayerTwitchAuthtoken,
            "PendingRewardView" => Self::PendingRewardView,
            _ => return Err(GameError::UnknownRequest(name.into())),
        })
    }
}

pub async fn dispatch(
    state: &AppState,
    session: Session,
    name: &str,
    args: CommandArguments<'_>,
) -> Result<String, GameError> {
    if !session.can_request(name) {
        return Err(GameError::InvalidAuth);
    }
    if name != "Poll" {
        tracing::debug!(command = name, "received command");
    }
    let command = Command::parse(name)?;
    let mut output = match command {
        Command::GetServerVersion => {
            system::get_server_version(state, &session).await?
        }
        Command::Poll => HandlerOutput::poll_delta(),
        Command::AccountCheck => account::account_check(state, &args).await?,
        Command::AccountCreate => {
            account::account_create(state, &session, &args).await?
        }
        Command::AccountLogin => account::account_login(state, &args).await?,
        Command::AccountDelete => {
            account::account_delete(state, &session, &args).await?
        }
        Command::AccountSetLanguage => {
            account::account_set_language(state, &session, &args).await?
        }
        Command::UserSettingsUpdate => {
            account::user_settings_update(state, &session, &args).await?
        }
        Command::PlayerTutorialStatus => {
            character::player_tutorial(state, &session, &args).await?
        }
        Command::PlayerSetDescription => {
            character::player_set_description(state, &session, &args).await?
        }
        Command::PlayerSetFace => {
            character::player_set_face(state, &session, &args).await?
        }
        Command::PlayerMountBuy => {
            character::player_mount_buy(state, &session, &args).await?
        }
        Command::PlayerAttributeIncrease => {
            character::player_attribute_increase(state, &session, &args).await?
        }
        Command::PlayerAdventureStart => {
            tavern::player_start_quest(state, &session, &args).await?
        }
        Command::PlayerAdventureFinished => {
            tavern::player_finish_quest(state, &session).await?
        }
        Command::PlayerWorkStart => {
            tavern::player_start_work(state, &session, &args).await?
        }
        Command::PlayerWorkStop => {
            tavern::player_stop_work(state, &session).await?
        }
        Command::PlayerWorkFinished => {
            tavern::player_finish_work(state, &session).await?
        }
        Command::PlayerGambleGold => {
            tavern::player_gamble_gold(state, &session, &args).await?
        }
        Command::PlayerGambleCoins => {
            tavern::player_gamble_coins(state, &session, &args).await?
        }
        Command::PlayerArenaEnemy => {
            arena::player_arena_enemy(state, &session).await?
        }
        Command::PlayerArenaFight => {
            arena::player_arena_fight(state, &session, &args).await?
        }
        Command::PlayerLookAt => {
            social::player_look_at(state, &session, &args).await?
        }
        Command::PlayerItemMove => {
            items::player_item_move(state, &session, &args).await?
        }
        Command::PlayerNewWares => {
            items::player_new_wares(state, &session, &args).await?
        }
        Command::ExpeditionStart => {
            expeditions::player_start_expedition(state, &session, &args).await?
        }
        Command::PlayerGetHallOfFame => {
            hall_of_fame::player_get_hof(state, &session, &args).await?
        }
        Command::GroupGetHallOfFame => {
            hall_of_fame::group_get_hof(state, &session, &args).await?
        }
        Command::PlayerPollScrapbook => HandlerOutput::success(),
        Command::PlayerHelpshiftAuthtoken => system::helpshift_token(),
        Command::PlayerTwitchAuthtoken => system::twitch_token(),
        Command::PendingRewardView => system::pending_reward_view(&args)?,
    };

    let active_session = output.new_session.as_ref().unwrap_or(&session);
    match output.poll {
        PollMode::None => {}
        PollMode::Full => {
            let snapshot = state
                .store
                .load_poll_snapshot(active_session.player_id)
                .await
                .map_err(map_store_error)?;
            let full = poll::compose_full(
                &snapshot,
                active_session,
                output.tracking,
                now_unix(),
            );
            state
                .poll_cache
                .remember_full(&active_session.session_id, &full);
            output.response.append(full);
        }
        PollMode::Delta => {
            let snapshot = state
                .store
                .load_poll_snapshot(active_session.player_id)
                .await
                .map_err(map_store_error)?;
            let full =
                poll::compose_full(&snapshot, active_session, None, now_unix());
            let delta = state
                .poll_cache
                .filter_delta(&active_session.session_id, full);
            output.response.append(delta);
        }
    }

    if output.response.is_empty() {
        Ok(sf_protocol::wire::success())
    } else {
        Ok(output.response.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::state::AppState;
    use sf_protocol::constants::{
        DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
    };
    use sf_protocol::crypto::{HASH_CONST, sha1_hash};
    use sf_protocol::wire::split_sections;

    fn test_config(dir: &std::path::Path) -> Config {
        Config {
            database: dir.join("test.db"),
            redirect_http: false,
            ..Config::default()
        }
    }

    fn unauth_session(state: &AppState) -> Session {
        Session {
            player_id: -1,
            world_id: state.world_id,
            session_id: DEFAULT_SESSION_ID.to_string(),
            crypto_id: DEFAULT_CRYPTO_ID.to_string(),
            crypto_key: DEFAULT_CRYPTO_KEY.to_string(),
            login_count: 1,
        }
    }

    #[tokio::test]
    async fn full_account_login_poll_and_hof_flow() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(test_config(dir.path())).await.unwrap();
        let unauth = unauth_session(&state);

        let create = CommandArguments(vec![
            "Hero", "secret", "hero@example.com", "1", "2", "13",
            "4,303,301,4,301,6,3,3,3", "0", "", "en", "",
        ]);
        let response =
            dispatch(&state, unauth.clone(), "AccountCreate", create)
                .await
                .unwrap();
        assert_eq!(response, "tracking.s:signup");

        let duplicate = CommandArguments(vec![
            "Hero", "secret", "hero@example.com", "1", "2", "13",
            "4,303,301,4,301,6,3,3,3", "0", "", "en", "",
        ]);
        assert!(matches!(
            dispatch(&state, unauth.clone(), "AccountCreate", duplicate).await,
            Err(GameError::CharacterExists)
        ));

        let pw_hash = sha1_hash(&format!("secret{HASH_CONST}"));
        let full_hash = sha1_hash(&format!("{pw_hash}1"));
        let login_args = CommandArguments(vec![
            "Hero", &full_hash, "1", "unity3d_webglplayer", "", "327000000000",
            "", "", "0", "2",
        ]);
        let login =
            dispatch(&state, unauth.clone(), "AccountLogin", login_args)
                .await
                .unwrap();
        assert!(login.contains("serverversion:2026"));
        let sections = split_sections(&login);
        let crypto_id = sections
            .iter()
            .find(|(k, _)| *k == "cryptoid")
            .map(|(_, v)| v.to_string())
            .unwrap();
        let session = state
            .store
            .session_by_crypto_id(state.world_id, &crypto_id)
            .await
            .unwrap()
            .unwrap();

        let delta = dispatch(
            &state,
            session.clone(),
            "Poll",
            CommandArguments(vec![""]),
        )
        .await
        .unwrap();
        assert!(!delta.contains("serverversion:"));
        assert!(delta.contains("resources:"));
        assert!(delta.contains("events:"));
        assert!(delta.contains("timestamp:"));

        let describe = dispatch(
            &state,
            session.clone(),
            "PlayerSetDescription",
            CommandArguments(vec!["hello world"]),
        )
        .await
        .unwrap();
        assert!(describe.contains("serverversion:2026"));
        assert!(describe.contains("owndescription.s:hello world"));

        let delta2 = dispatch(
            &state,
            session.clone(),
            "Poll",
            CommandArguments(vec![""]),
        )
        .await
        .unwrap();
        assert!(!delta2.contains("owndescription.s"));
        assert!(delta2.contains("resources:"));

        let start = dispatch(
            &state,
            session.clone(),
            "PlayerAdventureStart",
            CommandArguments(vec!["1", "0"]),
        )
        .await
        .unwrap();
        assert!(start.contains("adventure:"));
        assert!(start.contains("characterstatus:"));

        let hof = dispatch(
            &state,
            session.clone(),
            "PlayerGetHallOfFame",
            CommandArguments(vec!["0", "Hero", "0", "0"]),
        )
        .await
        .unwrap();
        assert!(hof.starts_with("Ranklistplayer.r:"));
        assert!(hof.contains(",Hero,"));

        let wrong = CommandArguments(vec![
            "Hero", "badhash", "1", "unity3d_webglplayer", "", "327000000000",
            "", "", "0", "2",
        ]);
        assert!(matches!(
            dispatch(&state, unauth, "AccountLogin", wrong).await,
            Err(GameError::WrongPassword)
        ));
    }
}
