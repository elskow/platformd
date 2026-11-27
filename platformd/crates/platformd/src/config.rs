use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub git: Git,
    #[serde(default)]
    pub paths: Paths,
    #[serde(default = "default_manage_systemd")]
    pub manage_systemd: bool,
    #[serde(default)]
    pub api: ApiConfig,
    #[serde(default)]
    pub dns: Dns,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Dns {
    #[serde(default)]
    pub suffix: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ApiConfig {
    #[serde(default)]
    pub secure_cookies: bool,
    #[serde(default)]
    pub allow_registration: bool,
    #[serde(default)]
    pub session_ttl_secs: Option<u64>,
}

fn default_manage_systemd() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Git {
    #[serde(default)]
    pub repo_url: String,
    #[serde(default = "default_branch")]
    pub branch: String,
    #[serde(default = "default_apps_yaml")]
    pub apps_yaml_path: String,
    #[serde(default = "default_poll")]
    pub poll_interval_secs: u64,
    #[serde(default)]
    pub commit: Option<String>,
}

impl Default for Git {
    fn default() -> Self {
        Git {
            repo_url: String::new(),
            branch: default_branch(),
            apps_yaml_path: default_apps_yaml(),
            poll_interval_secs: default_poll(),
            commit: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    #[serde(default = "default_ports_tbl")]
    pub ports_tbl: PathBuf,
    #[serde(default = "default_env_files")]
    pub env_files: PathBuf,
    #[serde(default = "default_state")]
    pub state: PathBuf,
    #[serde(default = "default_snapshot")]
    pub snapshot: PathBuf,
    #[serde(default = "default_helper_socket")]
    pub helper_socket: PathBuf,
    #[serde(default = "default_api_bind")]
    pub api_bind: String,
    #[serde(default = "default_accounts")]
    pub accounts: PathBuf,
    #[serde(default = "default_sessions")]
    pub sessions: PathBuf,
    #[serde(default = "default_audit")]
    pub audit: PathBuf,
    #[serde(default = "default_backups")]
    pub backups: PathBuf,
    #[serde(default = "default_history")]
    pub history: PathBuf,
    #[serde(default = "default_nginx_status")]
    pub nginx_status: String,
    #[serde(default = "default_status_interval")]
    pub status_interval_secs: u64,
}

fn default_status_interval() -> u64 {
    5
}

fn default_history() -> PathBuf {
    ".local/state/platformd/history.tbl".into()
}

fn default_nginx_status() -> String {
    "127.0.0.1:8080".into()
}

fn default_backups() -> PathBuf {
    ".local/state/platformd/backups".into()
}

fn default_audit() -> PathBuf {
    ".local/state/platformd/audit.json".into()
}

fn default_accounts() -> PathBuf {
    ".local/state/platformd/accounts.json".into()
}

fn default_sessions() -> PathBuf {
    ".local/state/platformd/sessions.json".into()
}

impl Default for Paths {
    fn default() -> Self {
        Paths {
            ports_tbl: default_ports_tbl(),
            env_files: default_env_files(),
            state: default_state(),
            snapshot: default_snapshot(),
            helper_socket: default_helper_socket(),
            api_bind: default_api_bind(),
            accounts: default_accounts(),
            sessions: default_sessions(),
            audit: default_audit(),
            backups: default_backups(),
            history: default_history(),
            nginx_status: default_nginx_status(),
            status_interval_secs: default_status_interval(),
        }
    }
}

fn default_branch() -> String {
    "main".into()
}
fn default_apps_yaml() -> String {
    "apps.yaml".into()
}
fn default_poll() -> u64 {
    120
}
fn default_ports_tbl() -> PathBuf {
    ".local/state/platformd/ports.tbl".into()
}
fn default_env_files() -> PathBuf {
    ".config/apps".into()
}
fn default_state() -> PathBuf {
    ".local/state/platformd/state.json".into()
}
fn default_snapshot() -> PathBuf {
    PathBuf::from("/var/www/snapshot/status.json")
}
fn default_helper_socket() -> PathBuf {
    platform_core::hpl::SOCKET_PATH.into()
}
fn default_api_bind() -> String {
    "127.0.0.1:8200".into()
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(&raw)
    }

    pub fn parse(raw: &str) -> Result<Self, ConfigError> {
        toml::from_str(raw).map_err(|source| ConfigError::Toml(source.to_string()))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid config: {0}")]
    Toml(String),
}
