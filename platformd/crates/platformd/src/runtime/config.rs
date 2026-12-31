use super::branding::BrandingConfig;
use super::policy::Policy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IngressMode {
    #[default]
    Tunnel,
    Public,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TlsMode {
    #[default]
    Certbot,
    Wildcard,
    External,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct IngressConfig {
    pub mode: IngressMode,
    pub tls_mode: TlsMode,
    pub console_host: Option<String>,
    pub acme_email: Option<String>,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub manage_systemd: bool,
    pub spec: Spec,
    pub paths: Paths,
    pub api: ApiConfig,
    pub dns: Dns,
    pub ingress: IngressConfig,
    pub branding: BrandingConfig,
    pub policy: Policy,
    pub projects: ProjectSettings,
    pub retention: Retention,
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
    pub public_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Spec {
    pub path: String,
    pub poll_interval_secs: u64,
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
    pub github: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectSettings {
    pub poll_interval_secs: u64,
    pub nix_timeout_secs: u64,
    pub max_contract_bytes: usize,
    pub nix_bin: String,
    pub default_quota_mib: u32,
    pub default_quota_apps: usize,
    pub build_timeout_secs: u64,
    pub max_build_log_bytes: usize,
    pub podman_bin: String,
    pub build_max_jobs: usize,
    pub build_cores: usize,
    pub build_mem_mib: u32,
    pub build_cpu_percent: u32,
    pub allow_ifd: bool,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        ProjectSettings {
            poll_interval_secs: 300,
            nix_timeout_secs: 60,
            max_contract_bytes: 1_048_576,
            nix_bin: "nix".into(),
            default_quota_mib: 256,
            default_quota_apps: 4,
            build_timeout_secs: 900,
            max_build_log_bytes: 1_048_576,
            podman_bin: "podman".into(),
            build_max_jobs: 1,
            build_cores: 2,
            build_mem_mib: 1024,
            build_cpu_percent: 150,
            allow_ifd: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Retention {
    pub images: bool,
    pub data: bool,
    pub nix: bool,
    pub nix_gc_interval_secs: u64,
    pub nix_gc_max_mib: u64,
}

impl Default for Retention {
    fn default() -> Self {
        Retention {
            images: true,
            data: true,
            nix: true,
            nix_gc_interval_secs: 86_400,
            nix_gc_max_mib: 0,
        }
    }
}

pub const STATE_DIR: &str = ".local/state/platformd";

impl Default for Config {
    fn default() -> Self {
        let projects = ProjectSettings::default();
        Config {
            manage_systemd: true,
            spec: Spec::default(),
            paths: Paths::default(),
            api: ApiConfig::default(),
            dns: Dns::default(),
            ingress: IngressConfig::default(),
            branding: BrandingConfig::default(),
            policy: Policy {
                projects: platform_domain::QuotaDefaults {
                    mib: projects.default_quota_mib,
                    apps: projects.default_quota_apps,
                },
                ..Policy::default()
            },
            projects,
            retention: Retention::default(),
        }
    }
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            path: "apps.yaml".into(),
            poll_interval_secs: 120,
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
            helper_socket: platform_hpl::SOCKET_PATH.into(),
            api_bind: "127.0.0.1:8200".into(),
            accounts: state.join("accounts.json"),
            sessions: state.join("sessions.json"),
            audit: state.join("audit.json"),
            backups: state.join("backups"),
            history: state.join("history.tbl"),
            nginx_status: "127.0.0.1:8080".into(),
            registry_auth: Path::new(".config/containers/auth.json").to_path_buf(),
            github: Path::new(".config/platformd/github.json").to_path_buf(),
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
        let table: toml::Value =
            toml::from_str(raw).map_err(|source| ConfigError::Toml(source.to_string()))?;
        let has_policy_projects = table
            .get("policy")
            .and_then(|policy| policy.get("projects"))
            .is_some();
        let mut config: Config =
            toml::from_str(raw).map_err(|source| ConfigError::Toml(source.to_string()))?;
        if !has_policy_projects {
            config.policy.projects = platform_domain::QuotaDefaults {
                mib: config.projects.default_quota_mib,
                apps: config.projects.default_quota_apps,
            };
        }
        if let Some(raw_url) = config.api.public_url.take() {
            let trimmed = raw_url.trim().trim_end_matches('/');
            let valid = !trimmed.is_empty()
                && (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                && trimmed.len() <= 512
                && !trimmed.bytes().any(|b| b.is_ascii_whitespace());
            if !valid {
                return Err(ConfigError::Toml(
                    "api.public_url must be an http(s) URL".into(),
                ));
            }
            config.api.public_url = Some(trimmed.to_string());
        }
        let mut branding_errors = std::collections::BTreeMap::new();
        super::branding::validate_branding(&mut config.branding, &mut branding_errors);
        if let Some((key, message)) = branding_errors.into_iter().next() {
            return Err(ConfigError::Toml(format!("{key}: {message}")));
        }
        Ok(config)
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
