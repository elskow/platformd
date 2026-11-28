//! The production [`Activation`]: every `systemctl` spawn in the workspace
//! lives in this file.

use super::port::{Activation, ActivationError};
use platform_core::{Name, UnitStatus};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// The one implementation that talks to systemd.
#[derive(Debug, Default, Clone, Copy)]
pub struct Systemd;

impl Systemd {
    pub fn new() -> Self {
        Systemd
    }
}

impl Activation for Systemd {
    fn daemon_reload(&self) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "daemon-reload"]))
    }

    fn ensure_network(&self) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "start",
            &format!("{}-network.service", crate::units::NETWORK),
        ]))
    }

    fn start_unit(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.service")]))
    }

    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.service")]))
    }

    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "reset-failed",
            &format!("app-{name}.service"),
            &format!("app-{name}-bridge.service"),
        ]))
    }

    /// The socket units are rendered and therefore `static`; systemd refuses
    /// `enable` on those. Starting it is what arms the socket.
    ///
    /// systemd refuses to listen while the triggered service is already active
    /// ("Socket service app-NAME-bridge.service already active, refusing"), so a
    /// bridge that is already up is stopped first and comes back
    /// socket-activated. An armed socket is left alone, which keeps this a no-op
    /// on a running workload.
    fn enable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        let socket = format!("app-{name}.socket");
        if is_active(&socket) {
            return Ok(());
        }
        let _ = run(Command::new("systemctl").args([
            "--user",
            "stop",
            &format!("app-{name}-bridge.service"),
        ]));
        run(Command::new("systemctl").args(["--user", "start", &socket]))
    }

    fn disable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        let _ =
            run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]));
        run(Command::new("systemctl").args([
            "--user",
            "stop",
            &format!("app-{name}-bridge.service"),
        ]))
    }

    fn ensure_socket(&self, name: &Name) -> Result<(), ActivationError> {
        if wake_path_ready(name) {
            return Ok(());
        }
        run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.socket")]))
    }

    fn restart_bridge(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "restart",
            &format!("app-{name}-bridge.service"),
        ]))
    }

    /// Rendered socket units are `static`; `stop` is the only lever. With the
    /// socket stopped, a request to the bridge gets a connection refused and no
    /// cold start is triggered. The unit files are removed right after by
    /// `install::uninstall`, so there is nothing left to disable.
    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]))
    }

    fn control_deployment(&self, unit: &str, action: &str) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", action, unit]))
    }

    fn inspect(&self, name: &Name) -> Result<UnitStatus, String> {
        let state = run_output(&["--user", "is-active", &format!("app-{name}.service")])?;
        let bridge = run_output(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
        let restarts = run_output(&[
            "--user",
            "show",
            &format!("app-{name}.service"),
            "--property=NRestarts",
            "--value",
        ])?;
        Ok(UnitStatus::parse(&state, &bridge, &restarts))
    }

    fn bridge_is_active(&self, name: &Name) -> Result<bool, String> {
        let output = run_output(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
        Ok(output.trim() == "active")
    }

    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget_secs: u64,
    ) -> Result<Duration, ActivationError> {
        probe_health(container_port, path, budget_secs)
    }
}

/// A request is served or cold-starts the workload when its socket is armed or
/// its bridge is already up. While awake, the bridge has consumed the socket,
/// so the socket alone is not evidence of health.
pub fn wake_path_ready(name: &Name) -> bool {
    is_active(&format!("app-{name}.socket")) || is_active(&format!("app-{name}-bridge.service"))
}

pub fn probe_health(
    container_port: u16,
    path: &str,
    budget_secs: u64,
) -> Result<std::time::Duration, ActivationError> {
    let started = std::time::Instant::now();
    let deadline = std::time::Duration::from_secs(budget_secs);
    let target = format!("127.0.0.1:{container_port}");
    let mut last_error = String::from("cold start budget elapsed");

    while started.elapsed() < deadline {
        match std::net::TcpStream::connect(&target) {
            Ok(mut stream) => {
                use std::io::{Read, Write};
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let request =
                    format!("GET {path} HTTP/1.1\r\nHost: {target}\r\nConnection: close\r\n\r\n");
                if stream.write_all(request.as_bytes()).is_ok() {
                    let mut response = String::new();
                    if stream.read_to_string(&mut response).is_ok() {
                        if let Some(status) = parse_status(&response) {
                            if (200..300).contains(&status) {
                                return Ok(started.elapsed());
                            }
                            last_error = format!("status {status}");
                        }
                    }
                }
            }
            Err(e) => last_error = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(ActivationError::Failed {
        stderr: format!("health probe failed: {last_error}"),
    })
}

fn parse_status(response: &str) -> Option<u16> {
    response
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn is_active(unit: &str) -> bool {
    run_output(&["--user", "is-active", unit])
        .map(|out| out.trim() == "active")
        .unwrap_or(false)
}

fn run_output(args: &[&str]) -> Result<String, String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("systemctl: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run(command: &mut Command) -> Result<(), ActivationError> {
    let output = command.output().map_err(ActivationError::Spawn)?;
    if output.status.success() {
        return Ok(());
    }
    Err(ActivationError::Failed {
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

pub fn unit_dir(home: &std::path::Path) -> PathBuf {
    home.join(".config/systemd/user")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_serving_unit_is_healthy_without_a_socket() {
        // The bridge consumed the socket while awake, so an asleep-looking
        // socket next to an active bridge is still a working workload.
        let status = UnitStatus::parse("active\n", "active\n", "0");
        assert!(status.serving(platform_core::Kind::Web));
    }

    #[test]
    fn an_inactive_unit_is_not_serving() {
        let status = UnitStatus::parse("inactive\n", "inactive\n", "0");
        assert!(!status.serving(platform_core::Kind::Service));
    }
}
