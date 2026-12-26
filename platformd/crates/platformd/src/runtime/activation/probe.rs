use super::port::ActivationError;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

pub(super) fn probe_health(
    container_port: u16,
    path: &str,
    budget_secs: u64,
) -> Result<Duration, ActivationError> {
    if path
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err(ActivationError::Failed {
            stderr: "health probe path contains invalid characters".to_string(),
        });
    }
    let started = Instant::now();
    let deadline = Duration::from_secs(budget_secs);
    let addr = SocketAddr::from(([127, 0, 0, 1], container_port));
    let mut last_error = String::from("cold start budget elapsed");

    while started.elapsed() < deadline {
        let remaining = deadline.saturating_sub(started.elapsed());
        let step_timeout = remaining
            .min(Duration::from_secs(2))
            .max(Duration::from_millis(50));
        match TcpStream::connect_timeout(&addr, step_timeout) {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(step_timeout));
                let _ = stream.set_write_timeout(Some(step_timeout));
                let request = format!(
                    "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{container_port}\r\nConnection: close\r\n\r\n"
                );
                if stream.write_all(request.as_bytes()).is_ok() {
                    let mut status_line = String::new();
                    let mut reader = BufReader::new(stream.take(1024));
                    if reader.read_line(&mut status_line).is_ok() {
                        if let Some(status) = parse_status(&status_line) {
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
        let sleep = deadline
            .saturating_sub(started.elapsed())
            .min(Duration::from_millis(200));
        if !sleep.is_zero() {
            std::thread::sleep(sleep);
        }
    }
    Err(ActivationError::Failed {
        stderr: format!("health probe failed: {last_error}"),
    })
}

fn parse_status(line: &str) -> Option<u16> {
    line.split_whitespace().nth(1)?.parse().ok()
}

pub(super) fn active_unit_set(args: &[String]) -> std::collections::BTreeSet<String> {
    let mut active = std::collections::BTreeSet::new();
    let Ok(raw) = super::systemd::run_output_owned_pub(args) else {
        return active;
    };
    let mut current_id = None::<String>;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            current_id = None;
            continue;
        }
        if let Some(id) = trimmed.strip_prefix("Id=") {
            current_id = Some(id.to_string());
        } else if let Some(state) = trimmed.strip_prefix("ActiveState=") {
            if state == "active" || state == "activating" {
                if let Some(id) = &current_id {
                    active.insert(id.clone());
                }
            }
        }
    }
    active
}

const SYSTEMCTL_TIMEOUT_SECS: u64 = 30;

pub(super) fn run_with_timeout(command: &mut std::process::Command) -> Result<(), ActivationError> {
    use std::process::Stdio;
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(ActivationError::Spawn)?;
    let stderr_pipe = child.stderr.take();
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stderr_pipe {
            let _ = pipe.take(16 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Instant::now() + Duration::from_secs(SYSTEMCTL_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stderr_thread.join();
                return Err(ActivationError::Timeout(SYSTEMCTL_TIMEOUT_SECS));
            }
            Err(err) => {
                let _ = stderr_thread.join();
                return Err(ActivationError::Spawn(err));
            }
        }
    };
    let stderr_bytes = stderr_thread.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    Err(ActivationError::Failed {
        stderr: String::from_utf8_lossy(&stderr_bytes).trim().to_string(),
    })
}
