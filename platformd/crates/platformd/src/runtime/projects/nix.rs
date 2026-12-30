use crate::runtime::config::{Config, ProjectSettings};
use platform_domain::RepoSlug;
use std::ffi::OsStr;
use std::io::Read as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::contract::ProjectContract;

pub(super) const CHILD_PATH: &str =
    "/run/current-system/sw/bin:/usr/local/bin:/usr/bin:/bin:/nix/var/nix/profiles/default/bin";
const STDERR_CAP: u64 = 65_536;
static CONF_SERIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CgroupMode {
    Disabled,
    SystemdUser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BuildLimits {
    pub timeout: Duration,
    pub max_jobs: usize,
    pub cores: usize,
    pub mem_mib: u32,
    pub cpu_percent: u32,
    pub allow_ifd: bool,
    pub cgroup: CgroupMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedContract {
    pub contract: ProjectContract,
    pub commit: String,
    pub nar_hash: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Nix {
    pub(super) binary: PathBuf,
    timeout: Duration,
    max_contract_bytes: usize,
    pub(super) build_limits: BuildLimits,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NixError {
    #[error("{tool} is not installed; projects need Nix and coreutils")]
    Unavailable { tool: String },
    #[error("nix timed out")]
    Timeout,
    #[error("nix exited {code}: {stderr}")]
    Failed { code: i32, stderr: String },
    #[error("nix wrote more than the contract byte cap")]
    OutputTooLarge,
    #[error("the flake metadata has no locked revision")]
    BadMetadata,
    #[error("{0}")]
    InvalidContract(String),
    #[error("nix build timed out")]
    BuildTimeout,
    #[error("nix build exited {code}")]
    BuildFailed { code: i32 },
    #[error("build output: {0}")]
    BadBuildOutput(String),
}

pub(super) struct TempNixConf(pub(super) PathBuf);

impl TempNixConf {
    pub(super) fn create(token: Option<&str>) -> Result<Self, NixError> {
        let dir = std::env::temp_dir();
        let serial = CONF_SERIAL.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            ".platformd-nix-conf-{}-{serial}",
            std::process::id()
        ));
        let config = nix_config(token);
        crate::runtime::atomic::write_atomic_private(&path, config.as_bytes()).map_err(|e| {
            NixError::Failed {
                code: -1,
                stderr: format!("cannot create nix config file: {e}"),
            }
        })?;
        Ok(TempNixConf(path))
    }
}

impl Drop for TempNixConf {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Nix {
    pub fn from_config(settings: &ProjectSettings) -> Self {
        Nix {
            binary: PathBuf::from(&settings.nix_bin),
            timeout: Duration::from_secs(settings.nix_timeout_secs),
            max_contract_bytes: settings.max_contract_bytes,
            build_limits: BuildLimits {
                timeout: Duration::from_secs(settings.build_timeout_secs.max(1)),
                max_jobs: settings.build_max_jobs.max(1),
                cores: settings.build_cores.max(1),
                mem_mib: settings.build_mem_mib,
                cpu_percent: settings.build_cpu_percent,
                allow_ifd: settings.allow_ifd,
                cgroup: CgroupMode::Disabled,
            },
        }
    }

    pub fn from_app_config(config: &Config) -> Self {
        let mut nix = Self::from_config(&config.projects);
        let wants_cgroup = config.manage_systemd
            && (config.projects.build_mem_mib > 0 || config.projects.build_cpu_percent > 0);
        if wants_cgroup {
            nix.build_limits.cgroup = CgroupMode::SystemdUser;
        }
        nix
    }

    pub fn resolve(
        &self,
        repo: &RepoSlug,
        path: &str,
        commit: &str,
        token: Option<&str>,
    ) -> Result<ResolvedContract, NixError> {
        let reference = reference(repo, path, commit);
        let metadata = self.run(&metadata_args(&reference), token)?;
        let (revision, nar_hash) = locked(&metadata)?;
        let eval = self.run(&eval_args(&reference), token)?;
        let value: serde_json::Value = serde_json::from_str(&eval)
            .map_err(|error| NixError::InvalidContract(error.to_string()))?;
        let contract: ProjectContract = serde_json::from_value(value)
            .map_err(|error| NixError::InvalidContract(error.to_string()))?;
        contract
            .validate()
            .map_err(|error| NixError::InvalidContract(error.to_string()))?;
        Ok(ResolvedContract {
            contract,
            commit: revision,
            nar_hash,
        })
    }

    fn run(&self, args: &[String], token: Option<&str>) -> Result<String, NixError> {
        let binary = self.locate_nix()?;
        let timeout = locate_timeout()?;
        let conf = TempNixConf::create(token)?;
        let mut command = Command::new(timeout);
        command
            .arg("--signal=TERM")
            .arg("--kill-after=5")
            .arg(self.timeout.as_secs().to_string())
            .arg(binary)
            .args(args)
            .env_clear()
            .env("PATH", CHILD_PATH)
            .env("NIX_USER_CONF_FILES", &conf.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        for name in ["HOME", "USER"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        let mut child = command.spawn().map_err(|_| NixError::Unavailable {
            tool: "timeout".to_string(),
        })?;
        let stdout_pipe = child.stdout.take().ok_or_else(|| NixError::Failed {
            code: -1,
            stderr: "nix stdout is not piped".to_string(),
        })?;
        let stderr_pipe = child.stderr.take().ok_or_else(|| NixError::Failed {
            code: -1,
            stderr: "nix stderr is not piped".to_string(),
        })?;
        let stderr_reader = std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = stderr_pipe.take(STDERR_CAP).read_to_end(&mut buffer);
            buffer
        });
        let mut stdout = Vec::new();
        let cap = u64::try_from(self.max_contract_bytes.saturating_add(1)).unwrap_or(u64::MAX);
        let read = stdout_pipe.take(cap).read_to_end(&mut stdout);
        if read.is_err() || stdout.len() > self.max_contract_bytes {
            kill_process_group(&mut child);
            let _ = child.wait();
            let _ = stderr_reader.join();
            if let Err(error) = read {
                return Err(NixError::Failed {
                    code: -1,
                    stderr: redact(&format!("cannot read nix output: {error}"), token),
                });
            }
            return Err(NixError::OutputTooLarge);
        }
        let stderr_bytes = stderr_reader.join().unwrap_or_default();
        let status = child.wait().map_err(|error| NixError::Failed {
            code: -1,
            stderr: redact(&error.to_string(), token),
        })?;
        let stderr = redact(&String::from_utf8_lossy(&stderr_bytes), token);
        let code = status.code().unwrap_or(-1);
        if !status.success() {
            if code == 124 || code == 137 {
                return Err(NixError::Timeout);
            }
            return Err(NixError::Failed { code, stderr });
        }
        String::from_utf8(stdout)
            .map_err(|_| NixError::InvalidContract("nix output was not valid UTF-8".to_string()))
    }

    pub(super) fn locate_nix(&self) -> Result<PathBuf, NixError> {
        let raw = self.binary.as_os_str();
        let text = raw.to_string_lossy();
        if text.contains('/') {
            if self.binary.is_file() {
                return Ok(self.binary.clone());
            }
            return Err(NixError::Unavailable {
                tool: "nix".to_string(),
            });
        }
        locate(&text, CHILD_PATH).ok_or_else(|| NixError::Unavailable {
            tool: "nix".to_string(),
        })
    }
}

#[cfg(unix)]
pub(super) fn kill_process_group(child: &mut std::process::Child) {
    if let Ok(pid) = i32::try_from(child.id()) {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        // SAFETY: `pid` is the positive process group ID created via `process_group(0)`.
        unsafe {
            let _ = kill(-pid, 9);
        }
    }
    let _ = child.kill();
}

#[cfg(not(unix))]
pub(super) fn kill_process_group(child: &mut std::process::Child) {
    let _ = child.kill();
}

pub(super) fn redact(text: &str, token: Option<&str>) -> String {
    match token {
        Some(secret) if !secret.is_empty() => text.replace(secret, "<redacted>"),
        _ => text.to_string(),
    }
}

pub(super) fn reference(repo: &RepoSlug, path: &str, commit: &str) -> String {
    let mut reference = format!("github:{}/{commit}", repo.as_str());
    if !path.is_empty() {
        reference.push_str("?dir=");
        reference.push_str(&crate::registry::resolve::percent_encode(path));
    }
    reference
}

fn metadata_args(reference: &str) -> Vec<String> {
    vec![
        "flake".to_string(),
        "metadata".to_string(),
        "--json".to_string(),
        "--no-update-lock-file".to_string(),
        "--no-write-lock-file".to_string(),
        "--option".to_string(),
        "use-registries".to_string(),
        "false".to_string(),
        "--option".to_string(),
        "accept-flake-config".to_string(),
        "false".to_string(),
        reference.to_string(),
    ]
}

fn eval_args(reference: &str) -> Vec<String> {
    vec![
        "eval".to_string(),
        "--json".to_string(),
        "--no-pretty".to_string(),
        "--no-update-lock-file".to_string(),
        "--no-write-lock-file".to_string(),
        "--option".to_string(),
        "use-registries".to_string(),
        "false".to_string(),
        "--option".to_string(),
        "accept-flake-config".to_string(),
        "false".to_string(),
        "--option".to_string(),
        "allow-import-from-derivation".to_string(),
        "false".to_string(),
        format!("{reference}#platformd"),
    ]
}

pub(super) fn nix_config(token: Option<&str>) -> String {
    let mut config = String::from("experimental-features = nix-command flakes\n");
    if let Some(token) = token {
        config.push_str("access-tokens = github.com=");
        config.push_str(token);
        config.push('\n');
    }
    config
}

pub(super) fn locate_timeout() -> Result<PathBuf, NixError> {
    let parent = std::env::var("PATH").unwrap_or_default();
    let search = if parent.is_empty() {
        CHILD_PATH.to_string()
    } else {
        format!("{CHILD_PATH}:{parent}")
    };
    locate("timeout", &search).ok_or_else(|| NixError::Unavailable {
        tool: "timeout".to_string(),
    })
}

fn locate(tool: &str, path: &str) -> Option<PathBuf> {
    std::env::split_paths(OsStr::new(path))
        .map(|dir| dir.join(tool))
        .find(|candidate| candidate.is_file())
}

fn locked(raw: &str) -> Result<(String, Option<String>), NixError> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| NixError::BadMetadata)?;
    let locked = value.get("locked").ok_or(NixError::BadMetadata)?;
    let rev = locked
        .get("rev")
        .and_then(serde_json::Value::as_str)
        .ok_or(NixError::BadMetadata)?
        .to_string();
    let nar_hash = locked
        .get("narHash")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    Ok((rev, nar_hash))
}
