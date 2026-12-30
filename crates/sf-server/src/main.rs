use std::convert::Infallible;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use hyper::body::Incoming;
use hyper::header::HOST;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use log::{debug, info, warn};
use sf_protocol::constants::DEFAULT_CRYPTO_ID;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

mod commands;
mod config;
mod http;
mod poll;
mod request;
mod state;
#[cfg(test)]
mod test_support;
mod util;
mod webclient;

use config::Config;
use http::{HttpResponse, parse_query};
use state::AppState;

struct SimpleLogger {
    default: log::LevelFilter,
    targets: Vec<(String, log::LevelFilter)>,
}

impl log::Log for SimpleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        let level = self
            .targets
            .iter()
            .rev()
            .find(|(target, _)| metadata.target().starts_with(target.as_str()))
            .map_or(self.default, |(_, level)| *level);
        metadata.level() <= level
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let _ = writeln!(
                std::io::stdout(),
                "{} {}: {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {
        let _ = std::io::stdout().flush();
    }
}

fn parse_level_filter(value: &str) -> Option<log::LevelFilter> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" => Some(log::LevelFilter::Off),
        "error" => Some(log::LevelFilter::Error),
        "warn" => Some(log::LevelFilter::Warn),
        "info" => Some(log::LevelFilter::Info),
        "debug" => Some(log::LevelFilter::Debug),
        "trace" => Some(log::LevelFilter::Trace),
        _ => None,
    }
}

fn init_logging() {
    let mut default = log::LevelFilter::Info;
    let mut targets = Vec::new();
    if let Ok(value) = std::env::var("RUST_LOG") {
        for part in value.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((target, level)) = part.split_once('=') {
                if let Some(level) = parse_level_filter(level) {
                    targets.push((target.trim().to_string(), level));
                }
            } else if let Some(level) = parse_level_filter(part) {
                default = level;
            }
        }
    }
    let max_level = targets
        .iter()
        .fold(default, |max, (_, level)| max.max(*level));
    let logger: &'static SimpleLogger =
        Box::leak(Box::new(SimpleLogger { default, targets }));
    let _ = log::set_logger(logger);
    log::set_max_level(max_level);
}

fn parse_config_arg() -> Result<PathBuf, String> {
    let mut config = PathBuf::from("config.toml");
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let Some(arg) = arg.to_str() else {
            return Err("arguments must be valid UTF-8".to_string());
        };
        match arg {
            "--config" => {
                let Some(path) = args.next() else {
                    return Err("--config requires a path".to_string());
                };
                config = PathBuf::from(path);
            }
            _ if arg.starts_with("--config=") => {
                config = PathBuf::from(&arg["--config=".len()..]);
            }
            "-h" | "--help" => {
                println!(
                    "sf-server {}\n\nUsage: sf-server [--config <PATH>]\n\nOptions:\n  --config <PATH>  Path to the TOML config file [default: config.toml]\n  -h, --help       Print help\n  -V, --version    Print version",
                    env!("CARGO_PKG_VERSION")
                );
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("sf-server {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            _ => return Err(format!("unexpected argument: {arg}")),
        }
    }
    Ok(config)
}

#[allow(deprecated)]
fn load_tls_config(
    cert_path: &std::path::Path,
    key_path: &std::path::Path,
) -> Result<rustls::ServerConfig, Box<dyn std::error::Error + Send + Sync>> {
    let cert_file = std::fs::File::open(cert_path)?;
    let mut cert_reader = std::io::BufReader::new(cert_file);
    let certs = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()?;
    let key_file = std::fs::File::open(key_path)?;
    let mut key_reader = std::io::BufReader::new(key_file);
    let key =
        rustls_pemfile::private_key(&mut key_reader)?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "no private key found",
            )
        })?;
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(certs, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

fn request_host(req: &Request<Incoming>) -> Option<String> {
    req.uri()
        .authority()
        .map(|authority| authority.as_str().to_string())
        .or_else(|| {
            req.headers()
                .get(HOST)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string)
        })
}

async fn route_https(
    state: Arc<AppState>,
    req: Request<Incoming>,
) -> HttpResponse {
    if req.method() != Method::GET {
        return HttpResponse::plain(StatusCode::METHOD_NOT_ALLOWED, "");
    }
    let path = req.uri().path().to_string();
    match path.as_str() {
        "/cmd.php" => {
            let params = parse_query(req.uri().query());
            request::handle_cmd(&state, &params).await
        }
        "/req.php" => {
            let params = parse_query(req.uri().query());
            request::handle_req(&state, &params).await
        }
        "/config.json" => {
            let host = request_host(&req);
            webclient::config_json(&state, host).await
        }
        "/js/build.json" => webclient::build_json(&state).await,
        "/shim.js" => webclient::shim(),
        "/" => webclient::index(),
        _ => HttpResponse::plain(StatusCode::NOT_FOUND, "not found"),
    }
}

async fn serve_https(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    state: Arc<AppState>,
) -> Result<(), std::io::Error> {
    loop {
        let (stream, _) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let stream = match acceptor.accept(stream).await {
                Ok(stream) => stream,
                Err(error) => {
                    warn!("TLS handshake failed: {error}");
                    return;
                }
            };
            let io = TokioIo::new(stream);
            let service = service_fn(move |req: Request<Incoming>| {
                let state = Arc::clone(&state);
                async move {
                    Ok::<_, Infallible>(
                        route_https(state, req).await.into_hyper(),
                    )
                }
            });
            if let Err(error) =
                http1::Builder::new().serve_connection(io, service).await
            {
                debug!("connection error: {error}");
            }
        });
    }
}

fn redirect_response(req: &Request<Incoming>, https_port: u16) -> HttpResponse {
    let Some(host) = request_host(req) else {
        return HttpResponse::plain(StatusCode::BAD_REQUEST, "");
    };
    let host = match host.rsplit_once(':') {
        Some((host, _)) => host.to_string(),
        None => host,
    };
    let path = req.uri().path_and_query().map_or("/", |path| path.as_str());
    HttpResponse::redirect(format!("https://{host}:{https_port}{path}"))
}

async fn serve_redirect(
    listener: TcpListener,
    https_port: u16,
) -> Result<(), std::io::Error> {
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let service =
                service_fn(move |req: Request<Incoming>| async move {
                    Ok::<_, Infallible>(
                        redirect_response(&req, https_port).into_hyper(),
                    )
                });
            let _ = http1::Builder::new().serve_connection(io, service).await;
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run())
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    init_logging();

    let config = Config::load(&parse_config_arg()?)?;
    let state = AppState::new(config.clone()).await?;

    if config.redirect_http {
        let http_addr = format!("{}:{}", config.bind, config.http_port);
        let https_port = config.https_port;
        let listener = TcpListener::bind(&http_addr).await?;
        tokio::spawn(async move {
            if let Err(error) = serve_redirect(listener, https_port).await {
                warn!("HTTP redirect server stopped: {error}");
            }
        });
    }

    let tls = load_tls_config(&config.tls_cert, &config.tls_key)
        .map_err(|error| {
            format!(
                "failed to load TLS cert {} / key {}: {error}. Run scripts/dev-cert.sh to generate them.",
                config.tls_cert.display(),
                config.tls_key.display()
            )
        })?;
    let addr = format!("{}:{}", config.bind, config.https_port);
    let listener = TcpListener::bind(&addr).await?;
    info!("listening on https://{addr}");
    debug!("crypto id default: {DEFAULT_CRYPTO_ID}");
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("shutdown signal received");
            std::process::exit(0);
        }
    });
    serve_https(listener, TlsAcceptor::from(Arc::new(tls)), state).await?;
    Ok(())
}
