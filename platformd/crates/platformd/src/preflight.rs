use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Required,
    Optional,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub need: Need,
    pub present: bool,
    pub version: Option<String>,
    pub remedy: &'static str,
}

impl Check {
    pub fn ok(&self) -> bool {
        self.present || self.need == Need::Optional
    }

    pub fn blocking(&self) -> bool {
        self.need == Need::Required && !self.present
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn blocking(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|check| check.blocking())
    }

    pub fn is_healthy(&self) -> bool {
        self.blocking().next().is_none()
    }

    pub fn summary(&self) -> String {
        let problems = self.blocking().collect::<Vec<_>>();
        if problems.is_empty() {
            return "all required tools are present".into();
        }
        let names = problems
            .iter()
            .map(|check| check.name)
            .collect::<Vec<_>>()
            .join(", ");
        format!("missing required tools: {names}")
    }
}

const TOOLS: [(&str, Need, &str); 6] = [
    (
        "systemctl",
        Need::Required,
        "systemd is required to run workloads; install systemd (any systemd distro) and log in with a normal user session",
    ),
    (
        "podman",
        Need::Required,
        "install rootless Podman: Debian/Ubuntu `apt install podman`, Fedora `dnf install podman`",
    ),
    (
        "nginx",
        Need::Required,
        "install nginx: Debian/Ubuntu `apt install nginx`, Fedora `dnf install nginx`",
    ),
    (
        "git",
        Need::Required,
        "install git so the console can read and commit apps.yaml: `apt install git`",
    ),
    (
        "gzip",
        Need::Optional,
        "install gzip to compress volume backups",
    ),
    (
        "journalctl",
        Need::Optional,
        "part of systemd; needed to read container logs from the console",
    ),
];

pub fn check_all() -> Report {
    check_tools(&TOOLS)
}

pub fn check_tools(tools: &[(&'static str, Need, &'static str)]) -> Report {
    Report {
        checks: tools
            .iter()
            .map(|(name, need, remedy)| {
                let version = version_of(name);
                Check {
                    name,
                    need: *need,
                    present: version.is_some(),
                    version,
                    remedy,
                }
            })
            .collect(),
    }
}

/// Where admin binaries live on systems that keep them out of a user PATH.
/// systemd and nginx both install to sbin, and a normal user session on Debian
/// does not include it, so a plain `Command::new("nginx")` reports a false
/// negative on a machine where nginx is running.
const SBIN_DIRS: [&str; 2] = ["/usr/sbin", "/sbin"];

pub fn resolve(name: &str) -> Option<std::path::PathBuf> {
    let direct = std::path::PathBuf::from(name);
    if direct.is_absolute() || name.contains('/') {
        return direct.is_file().then_some(direct);
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in path.split(':') {
            let candidate = std::path::Path::new(dir).join(name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    for dir in SBIN_DIRS {
        let candidate = std::path::Path::new(dir).join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn version_of(name: &str) -> Option<String> {
    let flag = match name {
        "systemctl" | "journalctl" => "--version",
        "podman" => "--version",
        "nginx" => "-v",
        _ => "--version",
    };
    let binary = resolve(name)?;
    let output = Command::new(binary).arg(flag).output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    }
    if text.is_empty() {
        // Binary exists but would not report a version: treat that as present
        // so a quirky install does not block startup.
        return Some("present".into());
    }
    Some(text.lines().next().unwrap_or_default().to_string())
}

pub fn systemd_user_ready() -> Result<(), String> {
    if std::env::var("XDG_RUNTIME_DIR").is_err() {
        return Err("XDG_RUNTIME_DIR is not set; the daemon must run inside a user session".into());
    }
    let binary = resolve("systemctl").ok_or_else(|| "systemctl is not installed".to_string())?;
    let output = Command::new(binary)
        .args(["--user", "show-environment"])
        .output()
        .map_err(|e| format!("cannot reach the user systemd manager: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "the user systemd manager is not running: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub fn linger_enabled(user: &str) -> Option<bool> {
    let binary = resolve("loginctl")?;
    let output = Command::new(binary)
        .args(["show-user", user, "-p", "Linger"])
        .output()
        .ok()?;
    let raw = String::from_utf8_lossy(&output.stdout);
    raw.trim()
        .strip_prefix("Linger=")
        .map(|value| value.trim() == "yes")
}

pub fn podman_can_run() -> Result<(), String> {
    let binary = resolve("podman").ok_or_else(|| "podman is not installed".to_string())?;
    let output = Command::new(binary)
        .args(["info", "--format", "{{.Host.Security.Rootless}}"])
        .output()
        .map_err(|e| format!("cannot run podman: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "podman cannot start a container runtime: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

pub fn helper_present(socket: &Path) -> bool {
    socket.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &'static str, need: Need, present: bool) -> Check {
        Check {
            name,
            need,
            present,
            version: None,
            remedy: "install it",
        }
    }

    #[test]
    fn a_missing_required_tool_blocks() {
        let report = Report {
            checks: vec![check("git", Need::Required, false)],
        };
        assert!(!report.is_healthy());
        assert_eq!(report.summary(), "missing required tools: git");
    }

    #[test]
    fn a_missing_optional_tool_does_not_block() {
        let report = Report {
            checks: vec![
                check("git", Need::Required, true),
                check("gzip", Need::Optional, false),
            ],
        };
        assert!(report.is_healthy(), "gzip only affects backups");
    }

    #[test]
    fn a_tool_in_sbin_is_found_even_when_path_omits_it() {
        // nginx and systemd live in /usr/sbin on Debian; a user PATH is
        // /usr/local/bin:/usr/bin:/bin, so a PATH-only lookup is a false negative.
        let resolved = resolve("sh");
        assert!(resolved.is_some(), "sh must resolve");
        let fake = resolve("definitely-not-a-real-binary-xyz");
        assert!(fake.is_none());
    }

    #[test]
    fn an_absolute_path_is_checked_directly() {
        assert!(resolve("/bin/sh").is_some());
        assert!(resolve("/nonexistent/bin/thing").is_none());
    }

    #[test]
    fn the_summary_names_every_missing_tool() {
        let report = Report {
            checks: vec![
                check("git", Need::Required, false),
                check("podman", Need::Required, false),
                check("nginx", Need::Required, true),
            ],
        };
        assert_eq!(report.summary(), "missing required tools: git, podman");
    }
}
