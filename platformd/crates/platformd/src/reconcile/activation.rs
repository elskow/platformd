use std::path::PathBuf;
use std::process::Command;

pub fn daemon_reload() -> Result<(), ActivationError> {
    run(Command::new("systemctl").args(["--user", "daemon-reload"]))
}

pub fn enable_socket(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args([
        "--user",
        "enable",
        "--now",
        &format!("app-{name}.socket"),
    ]))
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
    run(Command::new("systemctl").args([
        "--user",
        "disable",
        "--now",
        &format!("app-{name}.socket"),
    ]))
}

pub fn restart_bridge(name: &platform_core::Name) -> Result<(), ActivationError> {
    run(Command::new("systemctl").args([
        "--user",
        "restart",
        &format!("app-{name}-bridge.service"),
    ]))
}

pub fn stop_and_disable(name: &platform_core::Name) -> Result<(), ActivationError> {
    let _ = run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]));
    run(Command::new("systemctl").args(["--user", "disable", &format!("app-{name}.socket")]))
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
