use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Memory {
    pub total_kib: u64,
    pub available_kib: u64,
    pub swap_total_kib: u64,
    pub swap_free_kib: u64,
}

impl Memory {
    pub fn used_kib(self) -> u64 {
        self.total_kib.saturating_sub(self.available_kib)
    }

    pub fn swap_used_kib(self) -> u64 {
        self.swap_total_kib.saturating_sub(self.swap_free_kib)
    }

    pub fn used_percent(self) -> f32 {
        if self.total_kib == 0 {
            return 0.0;
        }
        count_as_f32(self.used_kib()) / count_as_f32(self.total_kib) * 100.0
    }
}

pub fn count_as_f32(n: u64) -> f32 {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let high = f32::from(u16::try_from(n >> 16).unwrap_or(u16::MAX));
    let low = f32::from(u16::try_from(n & 0xffff).unwrap_or(u16::MAX));
    high * 65_536.0 + low
}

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
            "SwapTotal" => memory.swap_total_kib = value,
            "SwapFree" => memory.swap_free_kib = value,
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
    use std::net::{TcpStream, ToSocketAddrs};
    let timeout = std::time::Duration::from_millis(500);
    let addr = address.to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    stream
        .write_all(b"GET /nginx_status HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .ok()?;
    let mut raw = String::new();
    stream.take(8192).read_to_string(&mut raw).ok()?;
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or(&raw);
    parse_nginx_status(body)
}

pub fn bridge_cpu_usec(name: &platform_domain::Name) -> Option<u64> {
    let uid = current_uid()?;
    for slice in ["app.slice/app-fleet.slice", "app.slice"] {
        let path = format!(
            "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/{slice}/app-{name}-bridge.service/cpu.stat"
        );
        let Ok(raw) = std::fs::read_to_string(path) else {
            continue;
        };
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("usage_usec ") {
                if let Ok(val) = rest.trim().parse::<u64>() {
                    return Some(val);
                }
            }
        }
    }
    None
}

fn workload_cgroup_file(name: &str, file: &str) -> Option<String> {
    let uid = current_uid()?;
    for slice in ["app.slice/app-fleet.slice", "app.slice"] {
        let path = format!(
            "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/{slice}/app-{name}.service/{file}"
        );
        if let Ok(raw) = std::fs::read_to_string(path) {
            return Some(raw);
        }
    }
    None
}

pub fn workload_memory_mib(name: &str) -> Option<u64> {
    let raw = workload_cgroup_file(name, "memory.current")?;
    let bytes = raw.trim().parse::<u64>().ok()?;
    Some(bytes / (1024 * 1024))
}

pub fn workload_oom_kills(name: &str) -> Option<u64> {
    let raw = workload_cgroup_file(name, "memory.events")?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("oom_kill ") {
            return rest.trim().parse::<u64>().ok();
        }
    }
    None
}

fn current_uid() -> Option<u32> {
    use std::sync::OnceLock;
    static UID: OnceLock<Option<u32>> = OnceLock::new();
    *UID.get_or_init(|| {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|line| line.starts_with("Uid:"))?;
        line.split_whitespace().nth(1)?.parse().ok()
    })
}
