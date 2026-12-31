use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

use super::build::normalize_log_line;
use super::nix::{locate_timeout, Nix, TempNixConf, CHILD_PATH};

const GC_TIMEOUT_SECS: u64 = 600;
const MIB: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NixGcStatus {
    Collected,
    PermissionDenied(String),
    Unavailable,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixGcReport {
    pub store: NixGcStatus,
    pub cache_files_removed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NixGcRecord {
    pub ran_at: u64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub cache_files_removed: usize,
}

impl NixGcRecord {
    pub fn from_report(report: &NixGcReport, ran_at: u64) -> Self {
        let (status, detail) = match &report.store {
            NixGcStatus::Collected => ("collected", None),
            NixGcStatus::PermissionDenied(msg) => ("permission_denied", Some(msg.clone())),
            NixGcStatus::Unavailable => ("unavailable", None),
            NixGcStatus::Failed(msg) => ("failed", Some(msg.clone())),
        };
        NixGcRecord {
            ran_at,
            status: status.to_string(),
            detail,
            cache_files_removed: report.cache_files_removed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NixGcView {
    pub running: bool,
    pub queued: bool,
    pub last: Option<NixGcRecord>,
}

pub(super) fn read_record(path: &Path) -> Option<NixGcRecord> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(super) fn write_record(path: &Path, record: &NixGcRecord) {
    if let Ok(raw) = serde_json::to_vec_pretty(record) {
        let _ = crate::runtime::atomic::write_atomic(path, &raw);
    }
}

pub(super) fn run(
    nix: &Nix,
    max_mib: u64,
    home: &Path,
    max_cache_age_secs: u64,
    now: u64,
) -> NixGcReport {
    let store = prune_store(nix, max_mib);
    let cache_files_removed = prune_user_cache(home, max_cache_age_secs, now);
    NixGcReport {
        store,
        cache_files_removed,
    }
}

pub(super) fn read_last_gc(path: &Path) -> u64 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

pub(super) fn write_last_gc(path: &Path, now: u64) {
    let _ = crate::runtime::atomic::write_atomic(path, now.to_string().as_bytes());
}

fn prune_store(nix: &Nix, max_mib: u64) -> NixGcStatus {
    let Ok(binary) = nix.locate_nix() else {
        return NixGcStatus::Unavailable;
    };
    let Ok(timeout) = locate_timeout() else {
        return NixGcStatus::Unavailable;
    };
    let conf = match TempNixConf::create(None) {
        Ok(conf) => conf,
        Err(error) => return NixGcStatus::Failed(error.to_string()),
    };
    let mut command = Command::new(timeout);
    command
        .arg("--signal=TERM")
        .arg("--kill-after=5")
        .arg(GC_TIMEOUT_SECS.to_string())
        .arg(binary)
        .arg("store")
        .arg("gc");
    if max_mib > 0 {
        command
            .arg("--max")
            .arg(max_mib.saturating_mul(MIB).to_string());
    }
    command
        .env_clear()
        .env("PATH", CHILD_PATH)
        .env("NIX_USER_CONF_FILES", &conf.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in ["HOME", "USER"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => return NixGcStatus::Failed(format!("cannot run nix store gc: {error}")),
    };
    if output.status.success() {
        return NixGcStatus::Collected;
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let summary = stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .map_or_else(
            || format!("exited {}", output.status.code().unwrap_or(-1)),
            normalize_log_line,
        );
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("trusted-users")
        || lower.contains("not a trusted user")
        || lower.contains("permission denied")
        || lower.contains("not allowed")
    {
        NixGcStatus::PermissionDenied(summary)
    } else {
        NixGcStatus::Failed(summary)
    }
}

fn prune_user_cache(home: &Path, max_age_secs: u64, now: u64) -> usize {
    let cache_root = nix_cache_root(home);
    let Ok(entries) = std::fs::read_dir(&cache_root) else {
        return 0;
    };
    let cutoff = now.saturating_sub(max_age_secs);
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) else {
            continue;
        };
        if !name.starts_with("tarball-cache") && !name.starts_with("eval-cache") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            removed += prune_dir(&path, cutoff);
        } else if meta.is_file()
            && is_older_than(&meta, cutoff)
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

fn prune_dir(dir: &Path, cutoff: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            removed += prune_dir(&path, cutoff);
        } else if meta.is_file()
            && is_older_than(&meta, cutoff)
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

fn is_older_than(meta: &std::fs::Metadata, cutoff: u64) -> bool {
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let secs = modified
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    secs < cutoff
}

fn nix_cache_root(home: &Path) -> PathBuf {
    let same_home = std::env::var_os("HOME").is_some_and(|env_home| Path::new(&env_home) == home);
    if same_home {
        if let Some(dir) = std::env::var_os("XDG_CACHE_HOME").filter(|value| !value.is_empty()) {
            return PathBuf::from(dir).join("nix");
        }
    }
    home.join(".cache/nix")
}
