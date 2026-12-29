use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::Response as AxumResponse;
use base64::Engine;
use sf_domain::{GameError, Session};
use sf_protocol::command::CommandArguments;
use sf_protocol::constants::{
    DEFAULT_CRYPTO_ID, DEFAULT_CRYPTO_KEY, DEFAULT_SESSION_ID,
};
use sf_protocol::crypto::decrypt_server_request;
use sf_protocol::wire::error_response;

use crate::commands;
use crate::state::AppState;

fn text_response(body: String) -> AxumResponse {
    AxumResponse::builder()
        .status(200)
        .header(CONTENT_TYPE, "text/plain; charset=UTF-8")
        .body(Body::from(body))
        .expect("valid response")
}

fn error_http(error: GameError) -> AxumResponse {
    if matches!(error, GameError::Internal) {
        tracing::error!("internal game error");
    }
    text_response(error_response(&error.protocol_message()))
}

async fn resolve_session(
    state: &AppState,
    crypto_id: &str,
) -> Result<Session, GameError> {
    if crypto_id == DEFAULT_CRYPTO_ID {
        return Ok(Session {
            player_id: -1,
            world_id: state.world_id,
            session_id: DEFAULT_SESSION_ID.to_string(),
            crypto_id: DEFAULT_CRYPTO_ID.to_string(),
            crypto_key: DEFAULT_CRYPTO_KEY.to_string(),
            login_count: 1,
        });
    }
    match state
        .store
        .session_by_crypto_id(state.world_id, crypto_id)
        .await
    {
        Ok(Some(session)) => Ok(session),
        Ok(None) => Err(GameError::InvalidAuth),
        Err(error) => {
            tracing::error!("session lookup failed: {error}");
            Err(GameError::Internal)
        }
    }
}

fn decode_command_args(encoded: &str) -> Result<String, GameError> {
    if encoded.is_empty() {
        return Ok(String::new());
    }
    let bytes = base64::engine::general_purpose::URL_SAFE
        .decode(encoded)
        .or_else(|_| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(encoded)
        })
        .map_err(|error| {
            tracing::error!("Error while decoding command_args: {error:?}");
            GameError::BadRequest
        })?;
    String::from_utf8(bytes).map_err(|error| {
        tracing::error!(
            "Error while converting command_args to UTF-8: {error:?}"
        );
        GameError::BadRequest
    })
}

async fn finish(result: Result<String, GameError>) -> AxumResponse {
    match result {
        Ok(body) => text_response(body),
        Err(error) => error_http(error),
    }
}

pub async fn handle_cmd(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> AxumResponse {
    let result = async {
        let name = params
            .get("req")
            .map(String::as_str)
            .ok_or(GameError::MissingArgument("request"))?;
        let crypto_id =
            params.get("sid").map_or(DEFAULT_CRYPTO_ID, String::as_str);
        let encoded = params.get("params").map(String::as_str).unwrap_or("");
        let command_args = decode_command_args(encoded)?;
        let session = resolve_session(&state, crypto_id).await?;
        let args = CommandArguments(command_args.split('/').collect());
        commands::dispatch(&state, session, name, args).await
    }
    .await;
    finish(result).await
}

pub async fn handle_req(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> AxumResponse {
    let result = async {
        let request = params
            .get("req")
            .map(String::as_str)
            .ok_or(GameError::MissingArgument("request parameter"))?;
        if request.len() < DEFAULT_CRYPTO_ID.len() + 5 {
            return Err(GameError::BadRequest);
        }
        let (crypto_id, encrypted) = request.split_at(DEFAULT_CRYPTO_ID.len());
        if encrypted.is_empty() {
            return Err(GameError::BadRequest);
        }
        let session = resolve_session(&state, crypto_id).await?;
        let decrypted = decrypt_server_request(encrypted, &session.crypto_key)
            .map_err(|_| GameError::BadRequest)?;
        let (request_session_id, rest) =
            decrypted.split_once('|').ok_or(GameError::BadRequest)?;
        if request_session_id != session.session_id {
            return Err(GameError::InvalidAuth);
        }
        let rest = rest.trim_matches('|');
        let (command_name, command_args) =
            rest.split_once(':').ok_or(GameError::BadRequest)?;
        let args = CommandArguments(command_args.split('/').collect());
        commands::dispatch(&state, session, command_name, args).await
    }
    .await;
    finish(result).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use sf_protocol::crypto::encrypt_server_request;

    fn test_config(dir: &std::path::Path) -> Config {
        Config {
            database: dir.join("test.db"),
            redirect_http: false,
            ..Config::default()
        }
    }

    async fn body_text(resp: AxumResponse) -> String {
        let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap();
        String::from_utf8_lossy(&bytes).to_string()
    }

    #[tokio::test]
    async fn encrypted_req_validates_session_id() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(test_config(dir.path())).await.unwrap();

        let plaintext = format!("{DEFAULT_SESSION_ID}|getserverversion:|");
        let encrypted =
            encrypt_server_request(&plaintext, DEFAULT_CRYPTO_KEY).unwrap();
        let req_value = format!("{DEFAULT_CRYPTO_ID}{encrypted}");
        let params = HashMap::from([("req".to_string(), req_value)]);
        let response =
            handle_req(State(std::sync::Arc::clone(&state)), Query(params))
                .await;
        let body = body_text(response).await;
        assert!(body.contains("serverversion:2026"), "{body}");

        let bad_plain = "bad|getserverversion:|";
        let bad_encrypted =
            encrypt_server_request(bad_plain, DEFAULT_CRYPTO_KEY).unwrap();
        let bad_value = format!("{DEFAULT_CRYPTO_ID}{bad_encrypted}");
        let bad_params = HashMap::from([("req".to_string(), bad_value)]);
        let response =
            handle_req(State(std::sync::Arc::clone(&state)), Query(bad_params))
                .await;
        let body = body_text(response).await;
        assert_eq!(body, "error:command requires valid session");
    }
}
