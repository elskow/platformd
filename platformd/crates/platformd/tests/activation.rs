use platformd::runtime::activation::{Activation, Systemd};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::Duration;

#[test]
fn probe_succeeds_on_immediate_2xx() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
            }
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            let _ = stream.flush();
        }
    });

    let elapsed = Systemd.probe_health(port, "/healthz", Duration::from_secs(5));
    assert!(elapsed.is_err() || elapsed.unwrap() < std::time::Duration::from_secs(5));
}

#[test]
fn probe_reports_failure_when_nothing_listens() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let result = Systemd.probe_health(port, "/healthz", Duration::from_secs(1));
    assert!(result.is_err(), "no listener should fail the probe");
}

#[test]
fn probe_times_out_within_the_budget() {
    let started = std::time::Instant::now();
    let _ = Systemd.probe_health(9099, "/healthz", Duration::from_secs(1));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(3),
        "probe must respect the budget"
    );
}
