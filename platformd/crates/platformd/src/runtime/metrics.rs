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
        count_as_f32(self.used_kib()) / count_as_f32(self.total_kib) * 100.0
    }
}

/// A counter as `f32`, via 16-bit halves so the conversion stays exact.
///
/// This reproduces `n as f32` bit-for-bit for every value that fits in `u32`;
/// counters too large for that saturate at `u32::MAX` instead of rounding.
/// `u64 -> f32` for counters, rounded once exactly as `n as f32` does.
///
/// Exact up to 2^24; above that the single addition rounds to nearest. Saturates
/// at `u32::MAX` rather than wrapping: a counter that large is already a bug.
pub fn count_as_f32(n: u64) -> f32 {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let high = f32::from(u16::try_from(n >> 16).unwrap_or(u16::MAX));
    let low = f32::from(u16::try_from(n & 0xffff).unwrap_or(u16::MAX));
    high * 65_536.0 + low
}

/// `u64 -> f64` for counters, rounded once exactly as `n as f64` does.
///
/// Exact up to 2^53; above that it rounds to nearest, as the cast does.
pub fn count_as_f64(n: u64) -> f64 {
    let high = f64::from(u32::try_from(n >> 32).unwrap_or(u32::MAX));
    let low = f64::from(u32::try_from(n & 0xffff_ffff).unwrap_or(u32::MAX));
    high * 4_294_967_296.0 + low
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
        // `as u64` truncated toward zero and saturated: negatives gave 0, infinities
        // gave u64::MAX. Clamping the sign first and saturating on overflow keeps both.
        seconds: std::time::Duration::try_from_secs_f32(seconds.max(0.0))
            .map_or(u64::MAX, |elapsed| elapsed.as_secs()),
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
    let mut idle = 0;
    let parts = io.split_whitespace().collect::<Vec<_>>();
    let mut index = 0;
    while index + 1 < parts.len() {
        let value = parts[index + 1].parse::<u64>().unwrap_or(0);
        match parts[index] {
            "Reading:" => reading = value,
            "Writing:" => writing = value,
            "Waiting:" => idle = value,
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
        waiting: idle,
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
