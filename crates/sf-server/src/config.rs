use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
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
        Self::parse(&text).map_err(|e| {
            format!("failed to parse config {}: {e}", path.display())
        })
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut config = Self::default();
        for (line_no, raw_line) in text.lines().enumerate() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!(
                    "line {}: expected key = value",
                    line_no + 1
                ));
            };
            let key = key.trim();
            let value = value.trim();
            let line_err =
                |message: String| format!("line {}: {message}", line_no + 1);
            match key {
                "bind" => {
                    config.bind = parse_string(value).map_err(line_err)?
                }
                "http_port" => {
                    config.http_port = parse_u16(value).map_err(line_err)?;
                }
                "https_port" => {
                    config.https_port = parse_u16(value).map_err(line_err)?;
                }
                "database" => {
                    config.database =
                        PathBuf::from(parse_string(value).map_err(line_err)?);
                }
                "tls_cert" => {
                    config.tls_cert =
                        PathBuf::from(parse_string(value).map_err(line_err)?);
                }
                "tls_key" => {
                    config.tls_key =
                        PathBuf::from(parse_string(value).map_err(line_err)?);
                }
                "redirect_http" => {
                    config.redirect_http =
                        parse_bool(value).map_err(line_err)?;
                }
                "world_ident" => {
                    config.world_ident =
                        parse_string(value).map_err(line_err)?;
                }
                "world_name" => {
                    config.world_name =
                        parse_string(value).map_err(line_err)?;
                }
                "upstream_base" => {
                    config.upstream_base =
                        parse_string(value).map_err(line_err)?;
                }
                "build_manifest_url" => {
                    config.build_manifest_url =
                        parse_string(value).map_err(line_err)?;
                }
                "config_json_url" => {
                    config.config_json_url =
                        parse_string(value).map_err(line_err)?;
                }
                _ => {}
            }
        }
        Ok(config)
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_string(value: &str) -> Result<String, String> {
    let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'))
    else {
        return Err(format!("expected quoted string, got {value}"));
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err("unterminated escape".to_string());
        };
        match next {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            other => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    Ok(out)
}

fn parse_bool(value: &str) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("expected true or false, got {value}")),
    }
}

fn parse_u16(value: &str) -> Result<u16, String> {
    value
        .parse::<u16>()
        .map_err(|_| format!("expected integer, got {value}"))
}
