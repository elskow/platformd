mod branding;
mod validate;

pub use validate::validate_and_normalize;

use crate::runtime::branding::BrandingConfig;
use crate::runtime::config::{Config, IngressMode, TlsMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut, Item, Table};

pub const DEFAULT_SESSION_TTL_SECS: u64 = 7 * 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSettings {
    pub dns: DnsSettings,
    pub api: ApiSettings,
    pub fleet: FleetSettings,
    pub projects: ProjectsSettings,
    pub retention: RetentionSettings,
    #[serde(default)]
    pub branding: BrandingConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsSettings {
    pub suffix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiSettings {
    pub public_url: Option<String>,
    pub allow_registration: bool,
    pub session_ttl_secs: Option<u64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetSettings {
    pub max_apps: usize,
    pub budget_mib: u32,
    pub default_quota_mib: u32,
    pub default_quota_apps: usize,
    pub warm_after_secs: u64,
    #[serde(default = "default_true")]
    pub enforce_limits: bool,
    #[serde(default = "default_true")]
    pub scale_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectsSettings {
    pub poll_interval_secs: u64,
    pub nix_timeout_secs: u64,
    pub build_timeout_secs: u64,
    pub max_build_log_bytes: usize,
    pub build_max_jobs: usize,
    pub build_cores: usize,
    pub build_mem_mib: u32,
    pub build_cpu_percent: u32,
    pub allow_ifd: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionSettings {
    pub images: bool,
    pub data: bool,
    pub nix: bool,
    pub nix_gc_interval_secs: u64,
    pub nix_gc_max_mib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostConfigSummary {
    pub config_path: String,
    pub config_writable: bool,
    pub api_bind: String,
    pub spec_path: String,
    pub manage_systemd: bool,
    pub secure_cookies: bool,
    pub nix_bin: String,
    pub podman_bin: String,
    pub max_connections: usize,
    pub max_contract_bytes: usize,
    pub ingress_mode: IngressMode,
    pub tls_mode: TlsMode,
    pub console_host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    Validation(BTreeMap<String, String>),
    ReadOnly(String),
    Io(String),
}

impl RuntimeSettings {
    pub fn from_config(config: &Config) -> Self {
        RuntimeSettings {
            dns: DnsSettings {
                suffix: config.dns.suffix.clone(),
            },
            api: ApiSettings {
                public_url: config.api.public_url.clone(),
                allow_registration: config.api.allow_registration,
                session_ttl_secs: config.api.session_ttl_secs,
            },
            fleet: FleetSettings {
                max_apps: config.policy.fleet.max_apps.get(),
                budget_mib: config.policy.fleet.budget_mib,
                default_quota_mib: config.policy.projects.mib,
                default_quota_apps: config.policy.projects.apps,
                warm_after_secs: config.policy.sleep.warm_after_secs.get().as_secs(),
                enforce_limits: config.policy.fleet.enforce_limits,
                scale_to_zero: config.policy.sleep.enabled,
            },
            projects: ProjectsSettings {
                poll_interval_secs: config.projects.poll_interval_secs,
                nix_timeout_secs: config.projects.nix_timeout_secs,
                build_timeout_secs: config.projects.build_timeout_secs,
                max_build_log_bytes: config.projects.max_build_log_bytes,
                build_max_jobs: config.projects.build_max_jobs,
                build_cores: config.projects.build_cores,
                build_mem_mib: config.projects.build_mem_mib,
                build_cpu_percent: config.projects.build_cpu_percent,
                allow_ifd: config.projects.allow_ifd,
            },
            retention: RetentionSettings {
                images: config.retention.images,
                data: config.retention.data,
                nix: config.retention.nix,
                nix_gc_interval_secs: config.retention.nix_gc_interval_secs,
                nix_gc_max_mib: config.retention.nix_gc_max_mib,
            },
            branding: config.branding.clone(),
        }
    }
}

impl HostConfigSummary {
    pub fn from_config(config: &Config, config_path: &Path) -> Self {
        HostConfigSummary {
            config_path: config_path.display().to_string(),
            config_writable: is_writable(config_path),
            api_bind: config.paths.api_bind.clone(),
            spec_path: config.spec.path.clone(),
            manage_systemd: config.manage_systemd,
            secure_cookies: config.api.secure_cookies,
            nix_bin: config.projects.nix_bin.clone(),
            podman_bin: config.projects.podman_bin.clone(),
            max_connections: config.policy.api.max_connections.get(),
            max_contract_bytes: config.projects.max_contract_bytes,
            ingress_mode: config.ingress.mode,
            tls_mode: config.ingress.tls_mode,
            console_host: config.ingress.console_host.clone(),
        }
    }
}

pub fn is_writable(path: &Path) -> bool {
    resolve_write_target(path).is_ok()
}

pub fn resolve_write_target(path: &Path) -> Result<PathBuf, SettingsError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            let target = if meta.file_type().is_symlink() {
                std::fs::canonicalize(path).map_err(|error| {
                    SettingsError::ReadOnly(format!(
                        "config symlink target cannot be resolved: {error}"
                    ))
                })?
            } else {
                path.to_path_buf()
            };
            let target_meta = std::fs::metadata(&target).map_err(|error| {
                SettingsError::ReadOnly(format!("config file is not accessible: {error}"))
            })?;
            if !target_meta.is_file() {
                return Err(SettingsError::ReadOnly(
                    "config path is not a regular file".into(),
                ));
            }
            if !meta_writable(&target_meta) {
                return Err(SettingsError::ReadOnly("config file is read-only".into()));
            }
            OpenOptions::new()
                .append(true)
                .open(&target)
                .map_err(|error| match error.kind() {
                    ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                        SettingsError::ReadOnly("config file is read-only".into())
                    }
                    _ => SettingsError::Io(format!("cannot open config for writing: {error}")),
                })?;
            if let Some(parent) = target.parent() {
                let pmeta = std::fs::metadata(parent).map_err(|error| {
                    SettingsError::ReadOnly(format!("config directory is not accessible: {error}"))
                })?;
                if !meta_writable(&pmeta) {
                    return Err(SettingsError::ReadOnly(
                        "config directory is read-only".into(),
                    ));
                }
            }
            Ok(target)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let mut ancestor = path.parent();
            while let Some(dir) = ancestor {
                match std::fs::metadata(dir) {
                    Ok(meta) => {
                        if meta_writable(&meta) {
                            return Ok(path.to_path_buf());
                        }
                        return Err(SettingsError::ReadOnly(
                            "config directory is read-only".into(),
                        ));
                    }
                    Err(err) if err.kind() == ErrorKind::NotFound => ancestor = dir.parent(),
                    Err(err) => {
                        return Err(SettingsError::ReadOnly(format!(
                            "config directory is not accessible: {err}"
                        )));
                    }
                }
            }
            Err(SettingsError::ReadOnly(
                "config directory is not writable".into(),
            ))
        }
        Err(error) => Err(SettingsError::ReadOnly(format!(
            "config file is not accessible: {error}"
        ))),
    }
}

fn meta_writable(meta: &std::fs::Metadata) -> bool {
    if meta.permissions().readonly() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if meta.permissions().mode() & 0o222 == 0 {
            return false;
        }
    }
    true
}

fn ensure_table<'a>(parent: &'a mut Table, key: &str) -> &'a mut Table {
    if !parent.contains_key(key) || !parent.get(key).is_some_and(Item::is_table) {
        let mut table = Table::new();
        table.set_implicit(false);
        parent.insert(key, Item::Table(table));
    }
    parent
        .entry(key)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .expect("ensured table")
}

fn to_i64(val: u64, key: &str) -> Result<i64, SettingsError> {
    i64::try_from(val).map_err(|_| SettingsError::Io(format!("{key} exceeds TOML integer range")))
}

fn to_i64_usize(val: usize, key: &str) -> Result<i64, SettingsError> {
    i64::try_from(val).map_err(|_| SettingsError::Io(format!("{key} exceeds TOML integer range")))
}

pub fn patch_toml(
    existing: &str,
    settings: &RuntimeSettings,
) -> Result<(String, Config), SettingsError> {
    let mut doc: DocumentMut = existing.parse().map_err(|error| {
        SettingsError::Io(format!("cannot parse existing config.toml: {error}"))
    })?;

    let dns = ensure_table(doc.as_table_mut(), "dns");
    dns["suffix"] = value(settings.dns.suffix.as_str());

    let api = ensure_table(doc.as_table_mut(), "api");
    api["allow_registration"] = value(settings.api.allow_registration);
    match &settings.api.public_url {
        Some(url) => api["public_url"] = value(url.as_str()),
        None => {
            api.remove("public_url");
        }
    }
    match settings.api.session_ttl_secs {
        Some(secs) => api["session_ttl_secs"] = value(to_i64(secs, "api.session_ttl_secs")?),
        None => {
            api.remove("session_ttl_secs");
        }
    }

    let has_policy_projects = doc
        .get("policy")
        .and_then(|item| item.get("projects"))
        .is_some();
    let policy = ensure_table(doc.as_table_mut(), "policy");
    policy.set_implicit(true);
    let fleet = ensure_table(policy, "fleet");
    fleet["max_apps"] = value(to_i64_usize(settings.fleet.max_apps, "fleet.max_apps")?);
    fleet["budget_mib"] = value(i64::from(settings.fleet.budget_mib));
    fleet["enforce_limits"] = value(settings.fleet.enforce_limits);
    let sleep = ensure_table(policy, "sleep");
    sleep["enabled"] = value(settings.fleet.scale_to_zero);
    sleep["warm_after_secs"] = value(to_i64(
        settings.fleet.warm_after_secs,
        "fleet.warm_after_secs",
    )?);
    if has_policy_projects {
        let pp = ensure_table(policy, "projects");
        pp["mib"] = value(i64::from(settings.fleet.default_quota_mib));
        pp["apps"] = value(to_i64_usize(
            settings.fleet.default_quota_apps,
            "fleet.default_quota_apps",
        )?);
    }

    let projects = ensure_table(doc.as_table_mut(), "projects");
    projects["poll_interval_secs"] = value(to_i64(
        settings.projects.poll_interval_secs,
        "projects.poll_interval_secs",
    )?);
    projects["nix_timeout_secs"] = value(to_i64(
        settings.projects.nix_timeout_secs,
        "projects.nix_timeout_secs",
    )?);
    projects["build_timeout_secs"] = value(to_i64(
        settings.projects.build_timeout_secs,
        "projects.build_timeout_secs",
    )?);
    projects["max_build_log_bytes"] = value(to_i64_usize(
        settings.projects.max_build_log_bytes,
        "projects.max_build_log_bytes",
    )?);
    projects["build_max_jobs"] = value(to_i64_usize(
        settings.projects.build_max_jobs,
        "projects.build_max_jobs",
    )?);
    projects["build_cores"] = value(to_i64_usize(
        settings.projects.build_cores,
        "projects.build_cores",
    )?);
    projects["build_mem_mib"] = value(i64::from(settings.projects.build_mem_mib));
    projects["build_cpu_percent"] = value(i64::from(settings.projects.build_cpu_percent));
    projects["allow_ifd"] = value(settings.projects.allow_ifd);
    projects["default_quota_mib"] = value(i64::from(settings.fleet.default_quota_mib));
    projects["default_quota_apps"] = value(to_i64_usize(
        settings.fleet.default_quota_apps,
        "fleet.default_quota_apps",
    )?);

    let retention = ensure_table(doc.as_table_mut(), "retention");
    retention["images"] = value(settings.retention.images);
    retention["data"] = value(settings.retention.data);
    retention["nix"] = value(settings.retention.nix);
    retention["nix_gc_interval_secs"] = value(to_i64(
        settings.retention.nix_gc_interval_secs,
        "retention.nix_gc_interval_secs",
    )?);
    retention["nix_gc_max_mib"] = value(to_i64(
        settings.retention.nix_gc_max_mib,
        "retention.nix_gc_max_mib",
    )?);

    branding::patch_branding(doc.as_table_mut(), &settings.branding);

    let rendered = doc.to_string();
    let parsed = Config::parse(&rendered)
        .map_err(|error| SettingsError::Io(format!("patched config failed validation: {error}")))?;
    Ok((rendered, parsed))
}

pub fn changed_keys(before: &RuntimeSettings, after: &RuntimeSettings) -> Vec<&'static str> {
    let mut keys = Vec::new();
    macro_rules! cmp {
        ($section:ident . $field:ident, $name:literal) => {
            if before.$section.$field != after.$section.$field {
                keys.push($name);
            }
        };
    }
    cmp!(dns.suffix, "dns.suffix");
    cmp!(api.public_url, "api.public_url");
    cmp!(api.allow_registration, "api.allow_registration");
    cmp!(api.session_ttl_secs, "api.session_ttl_secs");
    cmp!(fleet.max_apps, "fleet.max_apps");
    cmp!(fleet.budget_mib, "fleet.budget_mib");
    cmp!(fleet.enforce_limits, "fleet.enforce_limits");
    cmp!(fleet.scale_to_zero, "fleet.scale_to_zero");
    cmp!(fleet.default_quota_mib, "fleet.default_quota_mib");
    cmp!(fleet.default_quota_apps, "fleet.default_quota_apps");
    cmp!(fleet.warm_after_secs, "fleet.warm_after_secs");
    cmp!(projects.poll_interval_secs, "projects.poll_interval_secs");
    cmp!(projects.nix_timeout_secs, "projects.nix_timeout_secs");
    cmp!(projects.build_timeout_secs, "projects.build_timeout_secs");
    cmp!(projects.max_build_log_bytes, "projects.max_build_log_bytes");
    cmp!(projects.build_max_jobs, "projects.build_max_jobs");
    cmp!(projects.build_cores, "projects.build_cores");
    cmp!(projects.build_mem_mib, "projects.build_mem_mib");
    cmp!(projects.build_cpu_percent, "projects.build_cpu_percent");
    cmp!(projects.allow_ifd, "projects.allow_ifd");
    cmp!(retention.images, "retention.images");
    cmp!(retention.data, "retention.data");
    cmp!(retention.nix, "retention.nix");
    cmp!(
        retention.nix_gc_interval_secs,
        "retention.nix_gc_interval_secs"
    );
    cmp!(retention.nix_gc_max_mib, "retention.nix_gc_max_mib");
    cmp!(branding.name, "branding.name");
    cmp!(branding.root_mode, "branding.root_mode");
    cmp!(branding.custom_landing_path, "branding.custom_landing_path");
    cmp!(branding.custom_landing_url, "branding.custom_landing_url");
    cmp!(branding.logo_path, "branding.logo_path");
    cmp!(branding.favicon_path, "branding.favicon_path");
    cmp!(branding.accent_color, "branding.accent_color");
    cmp!(branding.custom_css_path, "branding.custom_css_path");
    cmp!(branding.support_url, "branding.support_url");
    cmp!(branding.footer_text, "branding.footer_text");
    cmp!(branding.show_powered_by, "branding.show_powered_by");
    cmp!(branding.error_pages_dir, "branding.error_pages_dir");
    keys
}

pub fn reconcile_needed(before: &Config, after: &Config) -> bool {
    before.dns.suffix != after.dns.suffix
        || before.policy.fleet != after.policy.fleet
        || before.policy.projects != after.policy.projects
        || before.policy.sleep != after.policy.sleep
        || before.retention != after.retention
        || crate::runtime::branding::branding_changed_for_nginx(before, after)
}

pub fn save(
    path: &Path,
    before: &Config,
    settings: &RuntimeSettings,
) -> Result<(Config, Vec<&'static str>), SettingsError> {
    let target = resolve_write_target(path)?;
    let existing = match std::fs::read_to_string(&target) {
        Ok(raw) => raw,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(SettingsError::Io(format!(
                "cannot read config.toml: {error}"
            )))
        }
    };
    let (rendered, parsed) = patch_toml(&existing, settings)?;
    crate::runtime::atomic::write_atomic(&target, rendered.as_bytes()).map_err(
        |error| match error.kind() {
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                SettingsError::ReadOnly("config file is read-only".into())
            }
            _ => SettingsError::Io(format!("cannot write config.toml: {error}")),
        },
    )?;
    let changed = changed_keys(&RuntimeSettings::from_config(before), settings);
    Ok((parsed, changed))
}
