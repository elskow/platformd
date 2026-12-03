use platformd::runtime::metrics::{parse_nginx_status, read_load, read_memory, Nginx};
use std::path::Path;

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
