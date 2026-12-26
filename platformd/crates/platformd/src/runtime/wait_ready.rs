use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

const DEFAULT_TIMEOUT_SECS: u64 = 15;
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(250);

struct Target {
    name: String,
    port: u16,
}

pub fn run(args: &[String]) -> i32 {
    let mut timeout_secs = DEFAULT_TIMEOUT_SECS;
    let mut in_netns = false;
    let mut raw_targets = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--timeout" => {
                if let Some(value) = args.get(index + 1).and_then(|v| v.parse::<u64>().ok()) {
                    timeout_secs = value.max(1);
                }
                index += 2;
            }
            "--in-netns" => {
                in_netns = true;
                index += 1;
            }
            target => {
                raw_targets.push(target.to_string());
                index += 1;
            }
        }
    }

    if raw_targets.is_empty() {
        return 0;
    }

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    if in_netns {
        let addrs: Vec<SocketAddr> = raw_targets
            .iter()
            .filter_map(|raw| raw.parse::<SocketAddr>().ok())
            .collect();
        if addrs.len() != raw_targets.len() {
            eprintln!("wait-ready: invalid socket address argument");
            return 1;
        }
        return i32::from(!probe_all(&addrs, deadline));
    }

    let targets: Vec<Target> = raw_targets
        .iter()
        .filter_map(|raw| {
            let (name, port) = raw.rsplit_once(':')?;
            let port = port.parse::<u16>().ok()?;
            (!name.is_empty()).then(|| Target {
                name: name.to_string(),
                port,
            })
        })
        .collect();
    if targets.len() != raw_targets.len() {
        eprintln!("wait-ready: expected <service>:<port> targets");
        return 1;
    }

    let Some(resolved) = resolve_ips(&targets, deadline) else {
        eprintln!("wait-ready: timed out resolving dependency container IPs");
        return 1;
    };

    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        eprintln!("wait-ready: timed out before probing dependencies");
        return 1;
    }
    let remaining_secs = remaining.as_secs().max(1);
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("wait-ready: cannot locate executable: {error}");
            return 1;
        }
    };

    let mut command = Command::new("podman");
    command
        .args(["unshare", "--rootless-netns"])
        .arg(exe)
        .args(["wait-ready", "--in-netns", "--timeout"])
        .arg(remaining_secs.to_string());
    for target in &targets {
        if let Some(ip) = resolved.get(&target.name) {
            command.arg(format!("{ip}:{}", target.port));
        }
    }
    match command.status() {
        Ok(status) if status.success() => 0,
        Ok(_) | Err(_) => 1,
    }
}

fn resolve_ips(targets: &[Target], deadline: Instant) -> Option<BTreeMap<String, String>> {
    let mut resolved = BTreeMap::new();
    while Instant::now() < deadline {
        let missing: Vec<&Target> = targets
            .iter()
            .filter(|target| !resolved.contains_key(&target.name))
            .collect();
        if missing.is_empty() {
            return Some(resolved);
        }
        let mut command = Command::new("podman");
        command.args([
            "inspect",
            "--format",
            "{{.Name}} {{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}",
        ]);
        for target in &missing {
            command.arg(format!("systemd-app-{}", target.name));
        }
        if let Ok(output) = command.output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                let Some(container) = parts.next() else {
                    continue;
                };
                let Some(ip) = parts.find(|part| part.parse::<std::net::IpAddr>().is_ok()) else {
                    continue;
                };
                let name = container.trim_start_matches('/').trim_start_matches("systemd-app-");
                resolved.insert(name.to_string(), ip.to_string());
            }
        }
        if resolved.len() == targets.len() {
            return Some(resolved);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn probe_all(addrs: &[SocketAddr], deadline: Instant) -> bool {
    let mut pending: Vec<SocketAddr> = addrs.to_vec();
    while Instant::now() < deadline {
        let mut handles = Vec::with_capacity(pending.len());
        for addr in &pending {
            let addr = *addr;
            handles.push(std::thread::spawn(move || {
                TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).is_ok()
            }));
        }
        let mut still_pending = Vec::new();
        for (addr, handle) in pending.into_iter().zip(handles) {
            let ready = handle.join().unwrap_or(false);
            if !ready {
                still_pending.push(addr);
            }
        }
        if still_pending.is_empty() {
            return true;
        }
        pending = still_pending;
        std::thread::sleep(POLL_INTERVAL);
    }
    false
}
