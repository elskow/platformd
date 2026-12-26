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
            command.arg(SocketAddr::new(*ip, target.port).to_string());
        }
    }
    match command.status() {
        Ok(status) if status.success() => 0,
        Ok(_) | Err(_) => 1,
    }
}

fn resolve_ips(
    targets: &[Target],
    deadline: Instant,
) -> Option<BTreeMap<String, std::net::IpAddr>> {
    let unique_names: std::collections::BTreeSet<&str> =
        targets.iter().map(|t| t.name.as_str()).collect();
    let mut resolved = BTreeMap::new();
    while Instant::now() < deadline {
        let missing: Vec<&str> = unique_names
            .iter()
            .copied()
            .filter(|name| !resolved.contains_key(*name))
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
        for name in &missing {
            command.arg(format!("systemd-app-{name}"));
        }
        if let Ok(output) = command.output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                let Some(container) = parts.next() else {
                    continue;
                };
                let Some(ip) = parts.find_map(|part| part.parse::<std::net::IpAddr>().ok()) else {
                    continue;
                };
                let name = container
                    .trim_start_matches('/')
                    .trim_start_matches("systemd-app-");
                resolved.insert(name.to_string(), ip);
            }
        }
        if resolved.len() == unique_names.len() {
            return Some(resolved);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn probe_all(addrs: &[SocketAddr], deadline: Instant) -> bool {
    let mut pending: Vec<SocketAddr> = addrs.to_vec();
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let timeout = remaining
            .min(CONNECT_TIMEOUT)
            .max(Duration::from_millis(20));
        pending.retain(|addr| TcpStream::connect_timeout(addr, timeout).is_err());
        if pending.is_empty() {
            return true;
        }
        let sleep = deadline
            .saturating_duration_since(Instant::now())
            .min(POLL_INTERVAL);
        if !sleep.is_zero() {
            std::thread::sleep(sleep);
        }
    }
    false
}
