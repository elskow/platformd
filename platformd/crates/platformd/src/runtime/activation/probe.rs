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
