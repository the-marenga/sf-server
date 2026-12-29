use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde_json::json;

use crate::state::AppState;

const INDEX_HTML: &str = include_str!("index.html");
const SHIM_JS: &str = include_str!("shim.js");

pub async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

pub async fn shim() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        SHIM_JS,
    )
}

pub async fn build_json(
    State(state): State<std::sync::Arc<AppState>>,
) -> Result<Response, StatusCode> {
    match state
        .fetch_cached(
            &state.config.build_manifest_url,
            Duration::from_secs(300),
        )
        .await
    {
        Ok(body) => Ok(([(header::CONTENT_TYPE, "application/json")], body)
            .into_response()),
        Err(error) => {
            tracing::error!("failed to fetch build manifest: {error}");
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

fn request_host(req: &Request) -> Option<String> {
    req.uri()
        .authority()
        .map(|a| a.as_str().to_string())
        .or_else(|| {
            req.headers()
                .get(header::HOST)
                .and_then(|h| h.to_str().ok())
                .map(str::to_string)
        })
}

pub async fn config_json(
    State(state): State<std::sync::Arc<AppState>>,
    req: Request,
) -> Result<Response, StatusCode> {
    let text = state
        .fetch_cached(&state.config.config_json_url, Duration::from_secs(300))
        .await
        .map_err(|error| {
            tracing::error!("failed to fetch upstream config.json: {error}");
            StatusCode::BAD_GATEWAY
        })?;
    let mut config: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| {
            tracing::error!("failed to parse upstream config.json: {error}");
            StatusCode::BAD_GATEWAY
        })?;
    let host = request_host(&req).ok_or(StatusCode::BAD_REQUEST)?;
    let worlds = state.store.list_worlds().await.map_err(|error| {
        tracing::error!("failed to list worlds: {error}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let servers: Vec<_> = worlds
        .into_iter()
        .map(|(id, ident)| {
            let hostname = if ident.is_empty() {
                host.clone()
            } else {
                format!("{ident}.{host}")
            };
            json!({
                "i": id * 2,
                "d": hostname,
                "c": "fu",
            })
        })
        .collect();
    config["servers"] = json!(servers);
    Ok((
        [(header::CONTENT_TYPE, "application/json")],
        config.to_string(),
    )
        .into_response())
}
