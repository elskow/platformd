use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Memory {
    pub total_kib: u64,
    pub available_kib: u64,
}

impl Memory {
    pub fn used_kib(self) -> u64 {
        self.total_kib.saturating_sub(self.available_kib)
    }

    pub fn used_percent(self) -> f32 {
        if self.total_kib == 0 {
            return 0.0;
        }
        (self.used_kib() as f32 / self.total_kib as f32) * 100.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Load {
    pub one: f32,
    pub five: f32,
    pub fifteen: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Uptime {
    pub seconds: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Nginx {
    pub active: u64,
    pub accepts: u64,
    pub handled: u64,
    pub requests: u64,
    pub reading: u64,
    pub writing: u64,
    pub waiting: u64,
}

impl Nginx {
    pub fn request_delta(self, previous: Nginx) -> u64 {
        self.requests.saturating_sub(previous.requests)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkloadMemory {
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    pub memory: Memory,
    pub load: Load,
    pub uptime: Uptime,
    pub nginx: Option<Nginx>,
    pub workloads: BTreeMap<String, WorkloadMemory>,
}

pub fn read() -> Sample {
    Sample {
        memory: read_memory(Path::new("/proc/meminfo")),
        load: read_load(Path::new("/proc/loadavg")),
        uptime: read_uptime(Path::new("/proc/uptime")),
        nginx: None,
        workloads: BTreeMap::new(),
    }
}

pub fn read_memory(path: &Path) -> Memory {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Memory::default();
    };
    let mut memory = Memory::default();
    for line in raw.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let value = rest
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        match key {
            "MemTotal" => memory.total_kib = value,
            "MemAvailable" => memory.available_kib = value,
            _ => {}
        }
    }
    memory
}

pub fn read_load(path: &Path) -> Load {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Load::default();
    };
    let mut parts = raw.split_whitespace();
    Load {
        one: parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
        five: parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
        fifteen: parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
    }
}

pub fn read_uptime(path: &Path) -> Uptime {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Uptime::default();
    };
    let seconds = raw
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    Uptime {
        seconds: seconds as u64,
    }
}

pub fn parse_nginx_status(raw: &str) -> Option<Nginx> {
    let mut lines = raw.lines().filter(|line| !line.trim().is_empty());
    let active = lines.next()?.trim().strip_prefix("Active connections: ")?;
    lines.next()?;
    let counters = lines
        .next()?
        .split_whitespace()
        .filter_map(|value| value.parse::<u64>().ok())
        .collect::<Vec<_>>();
    if counters.len() < 3 {
        return None;
    }
    let io = lines.next().unwrap_or_default();
    let mut reading = 0;
    let mut writing = 0;
    let mut waiting = 0;
    let parts = io.split_whitespace().collect::<Vec<_>>();
    let mut index = 0;
    while index + 1 < parts.len() {
        let value = parts[index + 1].parse::<u64>().unwrap_or(0);
        match parts[index] {
            "Reading:" => reading = value,
            "Writing:" => writing = value,
            "Waiting:" => waiting = value,
            _ => {}
        }
        index += 2;
    }
    Some(Nginx {
        active: active.trim().parse().ok()?,
        accepts: counters[0],
        handled: counters[1],
        requests: counters[2],
        reading,
        writing,
        waiting,
    })
}

pub fn fetch_nginx_status(address: &str) -> Option<Nginx> {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).ok()?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_millis(500)))
        .ok()?;
    stream
        .set_write_timeout(Some(std::time::Duration::from_millis(500)))
        .ok()?;
    stream
        .write_all(b"GET /nginx_status HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .ok()?;
    let mut raw = String::new();
    stream.take(8192).read_to_string(&mut raw).ok()?;
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or(&raw);
    parse_nginx_status(body)
}

pub fn read_unit_memory(unit: &str) -> Option<u64> {
    let output = std::process::Command::new("systemctl")
        .args(["--user", "show", unit, "-p", "MemoryCurrent", "--value"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    raw.trim().parse().ok()
}

pub fn read_cgroup_memory(path: &Path) -> Option<u64> {
    let raw = std::fs::read_to_string(path).ok()?;
    raw.trim().parse().ok()
}

pub fn discover_units(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("app-") && name.ends_with(".service") {
            found.push(path);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
