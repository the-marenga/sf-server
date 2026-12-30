use std::sync::Arc;
use std::time::Duration;

use hyper::StatusCode;

use crate::http::HttpResponse;
use crate::state::AppState;

const INDEX_HTML: &str = include_str!("index.html");
const SHIM_JS: &str = include_str!("shim.js");

pub fn index() -> HttpResponse {
    HttpResponse::html(INDEX_HTML)
}

pub fn shim() -> HttpResponse {
    HttpResponse::javascript(SHIM_JS)
}

pub async fn build_json(state: &Arc<AppState>) -> HttpResponse {
    match state
        .fetch_cached(
            &state.config.build_manifest_url,
            Duration::from_secs(300),
        )
        .await
    {
        Ok(body) => HttpResponse::json(body),
        Err(error) => {
            log::error!("failed to fetch build manifest: {error}");
            HttpResponse::plain(StatusCode::BAD_GATEWAY, "")
        }
    }
}

pub async fn config_json(
    state: &Arc<AppState>,
    host: Option<String>,
) -> HttpResponse {
    let text = match state
        .fetch_cached(&state.config.config_json_url, Duration::from_secs(300))
        .await
    {
        Ok(text) => text,
        Err(error) => {
            log::error!("failed to fetch upstream config.json: {error}");
            return HttpResponse::plain(StatusCode::BAD_GATEWAY, "");
        }
    };
    let mut config = match json::parse(&text) {
        Ok(config) => config,
        Err(error) => {
            log::error!("failed to parse upstream config.json: {error}");
            return HttpResponse::plain(StatusCode::BAD_GATEWAY, "");
        }
    };
    let Some(host) = host else {
        return HttpResponse::plain(StatusCode::BAD_REQUEST, "");
    };
    let worlds = match state.store.list_worlds().await {
        Ok(worlds) => worlds,
        Err(error) => {
            log::error!("failed to list worlds: {error}");
            return HttpResponse::plain(StatusCode::INTERNAL_SERVER_ERROR, "");
        }
    };
    let servers: Vec<_> = worlds
        .into_iter()
        .map(|(id, ident)| {
            let hostname = if ident.is_empty() {
                host.clone()
            } else {
                format!("{ident}.{host}")
            };
            let mut server = json::JsonValue::new_object();
            server["i"] = json::JsonValue::from(id * 2);
            server["d"] = json::JsonValue::from(hostname);
            server["c"] = json::JsonValue::from("fu");
            server
        })
        .collect();
    config["servers"] = json::JsonValue::Array(servers);
    HttpResponse::json(config.dump())
}
