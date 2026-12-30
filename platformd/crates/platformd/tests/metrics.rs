use platformd::runtime::metrics::{parse_nginx_status, read_load, read_memory, Nginx, NginxClient};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn parses_meminfo() {
    let dir = std::env::temp_dir().join(format!("platform-meminfo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("meminfo");
    std::fs::write(
        &path,
        "MemTotal:        3921100 kB\nMemFree:          131000 kB\nMemAvailable:    2869000 kB\n",
    )
    .unwrap();
    let memory = read_memory(&path);
    assert_eq!(memory.total_kib, 3_921_100);
    assert_eq!(memory.available_kib, 2_869_000);
    assert_eq!(memory.used_kib(), 1_052_100);
}

#[test]
fn missing_meminfo_is_zero_not_a_panic() {
    let memory = read_memory(Path::new("/nonexistent/meminfo"));
    assert_eq!(memory.total_kib, 0);
    assert_eq!(memory.used_percent(), 0.0);
}

#[test]
fn parses_loadavg() {
    let dir = std::env::temp_dir().join(format!("platform-loadavg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("loadavg");
    std::fs::write(&path, "0.42 0.55 0.61 2/312 45678\n").unwrap();
    let load = read_load(&path);
    assert_eq!(load.one, 0.42);
    assert_eq!(load.five, 0.55);
    assert_eq!(load.fifteen, 0.61);
}

#[test]
fn parses_nginx_status() {
    let raw = "Active connections: 3 \nserver accepts handled requests\n 1287 1287 14559 \nReading: 0 Writing: 1 Waiting: 2 \n";
    let status = parse_nginx_status(raw).expect("parsed");
    assert_eq!(status.active, 3);
    assert_eq!(status.requests, 14_559);
    assert_eq!(status.writing, 1);
    assert_eq!(status.waiting, 2);
}

#[test]
fn rejects_truncated_nginx_status() {
    assert!(parse_nginx_status("Active connections: 3\n").is_none());
}

fn nginx_response(active: u64) -> Vec<u8> {
    let body = format!(
        "Active connections: {active} \nserver accepts handled requests\n 1287 1287 14559 \nReading: 0 Writing: 1 Waiting: 2 \n"
    );
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
        body.len()
    );
    response.push_str(&body);
    response.into_bytes()
}

fn read_request(stream: &mut TcpStream) -> bool {
    let mut raw = Vec::new();
    let mut chunk = [0_u8; 256];
    loop {
        let Ok(read) = stream.read(&mut chunk) else {
            return false;
        };
        if read == 0 {
            return false;
        }
        raw.extend_from_slice(&chunk[..read]);
        if raw.windows(4).any(|window| window == b"\r\n\r\n") {
            return true;
        }
    }
}

#[test]
fn nginx_client_reuses_and_recovers_keep_alive_connections() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let address = listener.local_addr().expect("addr").to_string();
    let accepts = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&accepts);
    let server = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut connections = 0;
        while connections < 2 && Instant::now() < deadline {
            let mut stream = match listener.accept() {
                Ok((stream, _)) => {
                    seen.fetch_add(1, Ordering::SeqCst);
                    connections += 1;
                    stream
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(_) => break,
            };
            stream.set_nonblocking(false).expect("blocking");
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .expect("timeout");
            let requests = if connections == 1 { 2 } else { 1 };
            for index in 0..requests {
                if !read_request(&mut stream) {
                    break;
                }
                if stream.write_all(&nginx_response(3 + index)).is_err() {
                    break;
                }
            }
        }
    });

    let mut client = NginxClient::new();
    let first = client.fetch(&address).expect("first fetch");
    assert_eq!(first.active, 3);
    let second = client.fetch(&address).expect("reused fetch");
    assert_eq!(second.active, 4);
    let third = client.fetch(&address).expect("recovered fetch");
    assert_eq!(third.active, 3);
    drop(client);
    server.join().expect("server");
    assert_eq!(
        accepts.load(Ordering::SeqCst),
        2,
        "the first connection should serve two requests"
    );
}

#[test]
fn request_delta_never_underflows_on_counter_reset() {
    let before = Nginx {
        requests: 100,
        ..Nginx::default()
    };
    let after = Nginx {
        requests: 5,
        ..Nginx::default()
    };
    assert_eq!(after.request_delta(before), 0);
}
