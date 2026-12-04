use super::policy::Policy;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub manage_systemd: bool,
    pub git: Git,
    pub paths: Paths,
    pub api: ApiConfig,
    pub dns: Dns,
    pub policy: Policy,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Dns {
    pub suffix: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ApiConfig {
    pub secure_cookies: bool,
    pub allow_registration: bool,
    pub session_ttl_secs: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Git {
    pub repo_url: String,
    pub branch: String,
    pub apps_yaml_path: String,
    pub poll_interval_secs: u64,
    pub commit: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Paths {
    pub ports_tbl: PathBuf,
    pub env_files: PathBuf,
    pub state: PathBuf,
    pub snapshot: PathBuf,
    pub helper_socket: PathBuf,
    pub api_bind: String,
    pub accounts: PathBuf,
    pub sessions: PathBuf,
    pub audit: PathBuf,
    pub backups: PathBuf,
    pub history: PathBuf,
    pub nginx_status: String,
    pub registry_auth: PathBuf,
}

const STATE_DIR: &str = ".local/state/platformd";

impl Default for Config {
    fn default() -> Self {
        Config {
            manage_systemd: true,
            git: Git::default(),
            paths: Paths::default(),
            api: ApiConfig::default(),
            dns: Dns::default(),
            policy: Policy::default(),
        }
    }
}

impl Default for Git {
    fn default() -> Self {
        Git {
            repo_url: String::new(),
            branch: "main".into(),
            apps_yaml_path: "apps.yaml".into(),
            poll_interval_secs: 120,
            commit: None,
        }
    }
}

impl Default for Paths {
    fn default() -> Self {
        let state = Path::new(STATE_DIR);
        Paths {
            ports_tbl: state.join("ports.tbl"),
            env_files: Path::new(".config/apps").to_path_buf(),
            state: state.join("state.json"),
            snapshot: Path::new("/var/www/snapshot").join("status.json"),
            helper_socket: platform_domain::hpl::SOCKET_PATH.into(),
            api_bind: "127.0.0.1:8200".into(),
            accounts: state.join("accounts.json"),
            sessions: state.join("sessions.json"),
            audit: state.join("audit.json"),
            backups: state.join("backups"),
            history: state.join("history.tbl"),
            nginx_status: "127.0.0.1:8080".into(),
            registry_auth: Path::new(".config/containers/auth.json").to_path_buf(),
        }
    }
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
        if let Some(hint) = moved_key(raw) {
            return Err(ConfigError::Moved(hint));
        }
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
    #[error("invalid config: {0}")]
    Moved(String),
}

/// Point a pre-policy config at its new home instead of "unknown field".
fn moved_key(raw: &str) -> Option<String> {
    let value: toml::Value = toml::from_str(raw).ok()?;
    if value.get("budget_mib").is_some() {
        return Some("budget_mib moved to [policy.fleet] budget_mib".into());
    }
    if value
        .get("paths")
        .and_then(|paths| paths.get("status_interval_secs"))
        .is_some()
    {
        return Some("paths.status_interval_secs moved to [policy.refresh] watched".into());
    }
    None
}
