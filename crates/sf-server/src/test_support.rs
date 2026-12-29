use std::path::Path;

use sf_domain::Session;
use sf_protocol::command::CommandArguments;
use sf_protocol::constants::{
    DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
};
use sf_protocol::crypto::{HASH_CONST, sha1_hash};
use sf_protocol::wire::split_sections;

use crate::commands::dispatch;
use crate::config::Config;
use crate::state::AppState;

pub(crate) fn test_config(dir: &Path) -> Config {
    Config {
        database: dir.join("test.db"),
        redirect_http: false,
        ..Config::default()
    }
}

pub(crate) fn unauth_session(state: &AppState) -> Session {
    Session {
        player_id: -1,
        world_id: state.world_id,
        session_id: DEFAULT_SESSION_ID.to_string(),
        crypto_id: DEFAULT_CRYPTO_ID.to_string(),
        crypto_key: DEFAULT_CRYPTO_KEY.to_string(),
        login_count: 1,
    }
}

pub(crate) async fn create_account(
    state: &AppState,
    name: &str,
    password: &str,
    class: &str,
) {
    let unauth = unauth_session(state);
    let create_args = vec![
        name.to_string(),
        password.to_string(),
        format!("{name}@example.com"),
        "1".to_string(),
        "2".to_string(),
        class.to_string(),
        "4,303,301,4,301,6,3,3,3".to_string(),
        "0".to_string(),
        String::new(),
        "en".to_string(),
        String::new(),
    ];
    let refs: Vec<&str> = create_args.iter().map(String::as_str).collect();
    dispatch(state, unauth, "AccountCreate", CommandArguments(refs))
        .await
        .unwrap();
}

pub(crate) async fn login_account(
    state: &AppState,
    name: &str,
    password: &str,
) -> Session {
    let unauth = unauth_session(state);
    let pw_hash = sha1_hash(&format!("{password}{HASH_CONST}"));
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
    let login = dispatch(state, unauth, "AccountLogin", CommandArguments(refs))
        .await
        .unwrap();
    let crypto_id = split_sections(&login)
        .into_iter()
        .find_map(|(key, value)| (key == "cryptoid").then(|| value.to_string()))
        .unwrap();
    state
        .store
        .session_by_crypto_id(state.world_id, &crypto_id)
        .await
        .unwrap()
        .unwrap()
}

pub(crate) async fn create_and_login(state: &AppState, name: &str) -> Session {
    create_account(state, name, "secret", "1").await;
    login_account(state, name, "secret").await
}
