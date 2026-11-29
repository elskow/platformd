use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub manage_systemd: bool,
    pub budget_mib: u32,
    pub git: Git,
    pub paths: Paths,
    pub api: ApiConfig,
    pub dns: Dns,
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
    pub status_interval_secs: u64,
    pub registry_auth: PathBuf,
}

const STATE_DIR: &str = ".local/state/platformd";

impl Default for Config {
    fn default() -> Self {
        Config {
            manage_systemd: true,
            budget_mib: platform_core::BUDGET_LIMIT_MIB,
            git: Git::default(),
            paths: Paths::default(),
            api: ApiConfig::default(),
            dns: Dns::default(),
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
            helper_socket: platform_core::hpl::SOCKET_PATH.into(),
            api_bind: "127.0.0.1:8200".into(),
            accounts: state.join("accounts.json"),
            sessions: state.join("sessions.json"),
            audit: state.join("audit.json"),
            backups: state.join("backups"),
            history: state.join("history.tbl"),
            nginx_status: "127.0.0.1:8080".into(),
            registry_auth: Path::new(".config/containers/auth.json").to_path_buf(),
            status_interval_secs: 5,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_config_gets_sane_defaults() {
        let config = Config::parse("").expect("an empty file is a valid config");
        assert!(config.manage_systemd, "managing units is the whole point");
        assert_eq!(config.git.branch, "main");
        assert_eq!(config.git.poll_interval_secs, 120);
        assert_eq!(config.paths.status_interval_secs, 5);
        assert_eq!(
            config.paths.state,
            Path::new(".local/state/platformd/state.json")
        );
        assert_eq!(
            config.paths.snapshot,
            Path::new("/var/www/snapshot/status.json")
        );
        assert_eq!(config.paths.api_bind, "127.0.0.1:8200");
    }

    #[test]
    fn manage_systemd_can_be_turned_off_explicitly() {
        let config = Config::parse("manage_systemd = false").expect("valid");
        assert!(!config.manage_systemd);
    }

    #[test]
    fn a_partial_section_keeps_the_defaults_for_its_other_keys() {
        let config = Config::parse("[paths]\nsnapshot = \"/tmp/status.json\"\n").expect("valid");
        assert_eq!(config.paths.snapshot, Path::new("/tmp/status.json"));
        assert_eq!(
            config.paths.ports_tbl,
            Path::new(".local/state/platformd/ports.tbl"),
            "one key set must not zero the rest"
        );
        assert_eq!(config.paths.status_interval_secs, 5);
    }

    #[test]
    fn a_wrong_value_type_is_rejected_rather_than_coerced() {
        let error = Config::parse("manage_systemd = \"yes\"").expect_err("a string is not a bool");
        assert!(error.to_string().contains("invalid config"), "{error}");
    }

    #[test]
    fn every_path_default_is_absolute_or_home_relative() {
        let paths = Config::default().paths;
        assert!(paths.snapshot.is_absolute(), "served from /var/www");
        assert!(paths.helper_socket.is_absolute(), "lives in /run");
        assert!(!paths.state.is_absolute(), "state follows $HOME");
        assert!(!paths.history.is_absolute());
    }

    #[test]
    fn an_unknown_key_is_rejected() {
        let error = Config::parse("manag_smsd = true").expect_err("a typo must fail");
        assert!(error.to_string().contains("invalid config"), "{error}");
    }

    #[test]
    fn the_example_file_parses_and_matches_the_defaults() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("platformd.toml.example");
        let raw = std::fs::read_to_string(&path).expect("example config is shipped");
        let parsed = Config::parse(&raw).expect("the documented example must be valid");
        let defaults = Config::default();
        assert_eq!(parsed.manage_systemd, defaults.manage_systemd);
        assert_eq!(parsed.git, defaults.git);
        assert_eq!(parsed.paths, defaults.paths);
        assert_eq!(parsed.api, defaults.api);
        assert_eq!(parsed.dns, defaults.dns);
    }
}
