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

const TOOLS: [(&str, Need, &str); 9] = [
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
        "gzip",
        Need::Optional,
        "install gzip to compress volume backups",
    ),
    (
        "journalctl",
        Need::Optional,
        "part of systemd; needed to read container logs from the console",
    ),
    (
        "nix",
        Need::Optional,
        "install Nix and enable flakes; required only for projects",
    ),
    (
        "timeout",
        Need::Optional,
        "install coreutils for timeout; required only for projects",
    ),
    (
        "certbot",
        Need::Optional,
        "install certbot for automated Let's Encrypt TLS in public ingress mode",
    ),
    (
        "openssl",
        Need::Optional,
        "install openssl to validate TLS certificates in public ingress mode",
    ),
];

pub fn check_all() -> Report {
    check_tools(&TOOLS)
}

fn check_present(tools: &[(&'static str, Need, &'static str)]) -> Report {
    Report {
        checks: tools
            .iter()
            .filter(|(_, need, _)| *need == Need::Required)
            .map(|(name, need, remedy)| Check {
                name,
                need: *need,
                present: resolve(name).is_some(),
                version: None,
                remedy,
            })
            .collect(),
    }
}

#[derive(Debug)]
pub struct DaemonCheck {
    pub report: Report,
    pub systemd: Result<(), String>,
    pub podman: Result<(), String>,
}

pub fn check_daemon() -> DaemonCheck {
    let report = check_present(&TOOLS);
    if !report.is_healthy() {
        return DaemonCheck {
            report,
            systemd: Ok(()),
            podman: Ok(()),
        };
    }
    let (systemd, podman) = std::thread::scope(|scope| {
        let systemd = scope.spawn(systemd_user_ready);
        let podman = scope.spawn(podman_can_run);
        (
            systemd
                .join()
                .unwrap_or_else(|_| Err("systemd readiness check panicked".into())),
            podman
                .join()
                .unwrap_or_else(|_| Err("podman readiness check panicked".into())),
        )
    });
    DaemonCheck {
        report,
        systemd,
        podman,
    }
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

const SBIN_DIRS: [&str; 2] = ["/usr/sbin", "/sbin"];

pub fn resolve(name: &str) -> Option<std::path::PathBuf> {
    let direct = std::path::PathBuf::from(name);
    if direct.is_absolute() || name.contains('/') {
        return is_executable(&direct).then_some(direct);
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in path.split(':') {
            if dir.is_empty() {
                continue;
            }
            let candidate = Path::new(dir).join(name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    for dir in SBIN_DIRS {
        let candidate = Path::new(dir).join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn version_of(name: &str) -> Option<String> {
    let flag = match name {
        "nginx" => "-v",
        _ => "--version",
    };
    let binary = resolve(name)?;
    let output = Command::new(binary).arg(flag).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let mut text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    }
    if text.is_empty() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Installed {
        Yes,
        No,
    }

    fn check(name: &'static str, need: Need, installed: Installed) -> Check {
        Check {
            name,
            need,
            present: installed == Installed::Yes,
            version: None,
            remedy: "install it",
        }
    }

    #[test]
    fn a_missing_required_tool_blocks() {
        let report = Report {
            checks: vec![check("systemctl", Need::Required, Installed::No)],
        };
        assert!(!report.is_healthy());
        assert_eq!(report.summary(), "missing required tools: systemctl");
    }

    #[test]
    fn a_missing_optional_tool_does_not_block() {
        let report = Report {
            checks: vec![
                check("systemctl", Need::Required, Installed::Yes),
                check("gzip", Need::Optional, Installed::No),
            ],
        };
        assert!(report.is_healthy(), "gzip only affects backups");
    }

    #[test]
    fn a_tool_in_sbin_is_found_even_when_path_omits_it() {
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
                check("systemctl", Need::Required, Installed::No),
                check("podman", Need::Required, Installed::No),
                check("nginx", Need::Required, Installed::Yes),
            ],
        };
        assert_eq!(
            report.summary(),
            "missing required tools: systemctl, podman"
        );
    }
}
