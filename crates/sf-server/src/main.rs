use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::Request;
use axum::response::Redirect;
use axum::routing::get;
use clap::Parser;
use sf_protocol::constants::DEFAULT_CRYPTO_ID;
use tracing::{debug, info, warn};

mod commands;
mod config;
mod poll;
mod request;
mod state;
#[cfg(test)]
mod test_support;
mod util;
mod webclient;

use config::Config;
use state::AppState;

#[derive(Debug, Parser)]
#[command(about, version)]
struct Cli {
    /// Path to the TOML config file
    #[arg(long, default_value = "config.toml")]
    config: PathBuf,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let cli = Cli::parse();
    let config = Config::load(&cli.config)?;
    let state = AppState::new(config.clone()).await?;

    let app = axum::Router::new()
        .route("/cmd.php", get(request::handle_cmd))
        .route("/req.php", get(request::handle_req))
        .route("/config.json", get(webclient::config_json))
        .route("/js/build.json", get(webclient::build_json))
        .route("/shim.js", get(webclient::shim))
        .route("/", get(webclient::index))
        .with_state(Arc::clone(&state));

    if config.redirect_http {
        let http_addr = format!("{}:{}", config.bind, config.http_port);
        let https_port = config.https_port;
        let listener = tokio::net::TcpListener::bind(&http_addr).await?;
        tokio::spawn(async move {
            let redirect = move |req: Request| async move {
                let uri = req.uri().clone();
                let host = req
                    .headers()
                    .get(axum::http::header::HOST)
                    .and_then(|h| h.to_str().ok())
                    .map(str::to_string)
                    .or_else(|| {
                        uri.authority().map(|a| a.as_str().to_string())
                    });
                let Some(host) = host else {
                    return Err(axum::http::StatusCode::BAD_REQUEST);
                };
                let host = host
                    .rsplit_once(':')
                    .map_or(host.clone(), |(h, _)| h.to_string());
                let target = format!(
                    "https://{}:{}{}",
                    host,
                    https_port,
                    uri.path_and_query().map_or("/", |p| p.as_str())
                );
                Ok(Redirect::permanent(&target))
            };
            let redirect_app = axum::Router::new().fallback(redirect);
            if let Err(error) =
                axum::serve(listener, redirect_app.into_make_service()).await
            {
                warn!("HTTP redirect server stopped: {error}");
            }
        });
    }

    use axum_server::tls_rustls::RustlsConfig;
    let tls = RustlsConfig::from_pem_file(&config.tls_cert, &config.tls_key)
        .await
        .map_err(|error| {
            format!(
                "failed to load TLS cert {} / key {}: {error}. Run scripts/dev-cert.sh to generate them.",
                config.tls_cert.display(),
                config.tls_key.display()
            )
        })?;
    let addr = format!("{}:{}", config.bind, config.https_port)
        .parse::<std::net::SocketAddr>()?;
    info!("listening on https://{addr}");
    debug!("crypto id default: {DEFAULT_CRYPTO_ID}");
    let handle = axum_server::Handle::new();
    let shutdown = handle.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("shutdown signal received");
            shutdown.graceful_shutdown(Some(std::time::Duration::from_secs(5)));
        }
    });
    axum_server::bind_rustls(addr, tls)
        .handle(handle)
        .serve(app.into_make_service())
        .await?;
    Ok(())
}
