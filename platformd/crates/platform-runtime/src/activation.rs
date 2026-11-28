use std::path::PathBuf;
use std::process::Command;

pub fn daemon_reload() -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", "daemon-reload"]))
}

/// The socket units are rendered and therefore `static`; systemd refuses
/// `enable` on those. Starting it is what arms the socket, and the reconcile
/// tick re-arms every workload whose deployment is not stopped.
///
/// systemd refuses to listen while the triggered service is already active
/// ("Socket service app-NAME-bridge.service already active, refusing"), so a
/// bridge that is already up is stopped first and comes back socket-activated.
/// An armed socket is left alone, which keeps this a no-op on a running
/// workload.
pub fn enable_socket(name: &platform_core::Name) -> Result<(), ActivationError> {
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

/// A request is served or cold-starts the workload when its socket is armed or
/// its bridge is already up. While awake, the bridge has consumed the socket,
/// so the socket alone is not evidence of health.
pub fn wake_path_ready(name: &platform_core::Name) -> bool {
    is_active(&format!("app-{name}.socket")) || is_active(&format!("app-{name}-bridge.service"))
}

/// Arms an unarmed socket without disturbing a serving bridge. This is the
/// heal primitive: running it on an awake workload is a no-op.
pub fn ensure_socket(name: &platform_core::Name) -> Result<(), ActivationError> {
    if wake_path_ready(name) {
        return Ok(());
    }
    run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.socket")]))
}

fn is_active(unit: &str) -> bool {
    run_output(&["--user", "is-active", unit])
        .map(|out| out.trim() == "active")
        .unwrap_or(false)
}

fn run_output(args: &[&str]) -> Result<String, ActivationError> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(ActivationError::Spawn)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn stop(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.service")]))
}

pub fn reset_failed(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args([
        "--user",
        "reset-failed",
        &format!("app-{name}.service"),
        &format!("app-{name}-bridge.service"),
    ]))
}

pub fn ensure_network() -> Result<(), ActivationError> {
    run(Command::new("systemctl").args([
        "--user",
        "start",
        &format!("{}-network.service", crate::units::NETWORK),
    ]))
}

pub fn start_unit(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.service")]))
}

pub fn control_deployment(unit: &str, action: &str) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", action, unit]))
}

pub fn disable_socket(name: &platform_core::Name) -> Result<(), ActivationError> {
    let _ = run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]));
    run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}-bridge.service")]))
}

pub fn restart_bridge(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args([
        "--user",
        "restart",
        &format!("app-{name}-bridge.service"),
    ]))
}

/// Rendered socket units are `static`; `stop` is the only lever. With the
/// socket stopped, a request to the bridge gets a connection refused and no
/// cold start is triggered.
pub fn stop_and_disable(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]))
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
    Err(ActivationError::ProbeFailed { last_error })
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

#[derive(Debug, thiserror::Error)]
pub enum ActivationError {
    #[error("cannot run systemctl: {0}")]
    Spawn(std::io::Error),
    #[error("systemctl failed: {stderr}")]
    Failed { stderr: String },
    #[error("health probe failed: {last_error}")]
    ProbeFailed { last_error: String },
}
