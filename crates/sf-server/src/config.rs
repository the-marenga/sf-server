use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bind: String,
    pub http_port: u16,
    pub https_port: u16,
    pub database: PathBuf,
    pub tls_cert: PathBuf,
    pub tls_key: PathBuf,
    pub redirect_http: bool,
    pub world_ident: String,
    pub world_name: String,
    pub upstream_base: String,
    pub build_manifest_url: String,
    pub config_json_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1".to_string(),
            http_port: 6767,
            https_port: 6768,
            database: PathBuf::from("data/sf.db"),
            tls_cert: PathBuf::from("certs/localhost.crt"),
            tls_key: PathBuf::from("certs/localhost.key"),
            redirect_http: true,
            world_ident: String::new(),
            world_name: "Local".to_string(),
            upstream_base: "https://sfgame.net".to_string(),
            build_manifest_url: "https://sfgame.net/js/build.json".to_string(),
            config_json_url: "https://sfgame.net/config.json".to_string(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path).map_err(|e| {
            format!("failed to read config {}: {e}", path.display())
        })?;
        toml::from_str(&text).map_err(|e| {
            format!("failed to parse config {}: {e}", path.display())
        })
    }
}
