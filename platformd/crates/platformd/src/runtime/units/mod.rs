use platform_domain::{App, Health, Kind, Mem};
use std::collections::BTreeMap;
use std::fmt::Write;

pub const NETWORK: &str = "app-network";
pub const FLEET_SLICE: &str = "app-fleet.slice";
pub const DEFAULT_ENV_DIR: &str = "%h/.config/apps";

#[derive(Debug, Clone, PartialEq)]
pub struct Units {
    pub socket: Option<String>,
    pub bridge: Option<String>,
    pub container: String,
}

impl Units {
    pub fn contents(&self) -> Vec<&str> {
        let mut out = Vec::with_capacity(3);
        if let Some(socket) = &self.socket {
            out.push(socket.as_str());
        }
        if let Some(bridge) = &self.bridge {
            out.push(bridge.as_str());
        }
        out.push(self.container.as_str());
        out
    }

    pub fn files(&self, name: &platform_domain::Name) -> Vec<(String, String)> {
        let mut files = Vec::with_capacity(3);
        if let Some(socket) = &self.socket {
            files.push((format!("app-{name}.socket"), socket.clone()));
        }
        if let Some(bridge) = &self.bridge {
            files.push((format!("app-{name}-bridge.service"), bridge.clone()));
        }
        files.push((format!("app-{name}.container"), self.container.clone()));
        files
    }
}

pub fn network_unit(revision: &str) -> String {
    let header = header(revision);
    format!("{header}[Unit]\nDescription=Workload network\n\n[Network]\nNetworkName={NETWORK}\nDriver=bridge\n")
}

pub fn fleet_slice_unit(budget_mib: u32, revision: &str) -> String {
    let header = header(revision);
    let high = (u64::from(budget_mib) * 90 / 100)
        .max(64)
        .min(u64::from(budget_mib));
    format!(
        "{header}[Unit]\nDescription=platformd workload fleet memory slice\n\n[Slice]\nMemoryHigh={high}M\nMemoryMax={budget_mib}M\n"
    )
}

pub fn deployment_target(
    revision: &str,
    deployment: &str,
    members: &[&platform_domain::App],
) -> String {
    let mut body = String::new();
    body.push_str("[Unit]\n");
    let _ = writeln!(body, "Description=Deployment {deployment}");
    body.push('\n');
    let always_on = members
        .iter()
        .filter(|member| member.kind == Kind::Job)
        .collect::<Vec<_>>();
    for member in &always_on {
        let _ = writeln!(body, "Requires=app-{}.service", member.name);
    }
    body.push('\n');
    for member in &always_on {
        let _ = writeln!(body, "After=app-{}.service", member.name);
    }
    format!("# rendered by platformd from apps.yaml @ {revision}; do not edit\n{body}")
}

pub fn render(app: &App, revision: &str) -> Units {
    render_with_env(app, revision, DEFAULT_ENV_DIR)
}

pub fn render_with_env(app: &App, revision: &str, env_dir: &str) -> Units {
    render_with_links(app, revision, env_dir, &BTreeMap::new())
}

pub fn render_with_links(
    app: &App,
    revision: &str,
    env_dir: &str,
    service_ports: &BTreeMap<&str, u16>,
) -> Units {
    let header = header(revision);
    let socket_activated = app.kind.socket_activated();
    Units {
        socket: socket_activated.then(|| socket_unit(app, &header)),
        bridge: socket_activated.then(|| bridge_unit(app, &header)),
        container: container_unit(app, &header, env_dir, service_ports),
    }
}

pub fn service_ports<'a>(apps: impl IntoIterator<Item = &'a App>) -> BTreeMap<&'a str, u16> {
    apps.into_iter()
        .filter(|app| app.kind == Kind::Service && app.health != Health::None)
        .map(|app| (app.name.as_str(), app.port.container()))
        .collect()
}

fn header(revision: &str) -> String {
    format!("# rendered by platformd from apps.yaml @ {revision}; do not edit\n")
}

fn socket_unit(app: &App, header: &str) -> String {
    let part_of = match app.deployment_name() {
        Some(deployment) => format!("PartOf=deployment-{deployment}.target\n"),
        None => String::new(),
    };
    format!(
        "{header}[Unit]\nDescription=Wake app-{name}\n{part_of}\n[Socket]\n\
         ListenStream=127.0.0.1:{port}\n\
         Accept=no\n\
         Service=app-{name}-bridge.service\n",
        port = app.port.get(),
        name = app.name
    )
}

fn bridge_unit(app: &App, header: &str) -> String {
    let part_of = match app.deployment_name() {
        Some(deployment) => format!("PartOf=deployment-{deployment}.target\n"),
        None => String::new(),
    };
    format!(
        "{header}[Unit]\n\
         Wants=app-{name}.service\n\
         {part_of}\
         [Service]\n\
         ExecStart=/usr/lib/systemd/systemd-socket-proxyd --exit-idle-time={idle} 127.0.0.1:{target}\n",
        name = app.name,
        idle = app.idle_timeout.secs_value(),
        target = app.port.container()
    )
}

fn restart_policy(kind: Kind) -> &'static str {
    match kind {
        Kind::Web | Kind::Service => "on-failure",
        Kind::Job => "no",
    }
}

fn memory_high(mem: Mem) -> String {
    let limit = u64::from(mem.mib_value());
    let high = (limit * 85 / 100).max(16).min(limit);
    format!("{high}M")
}

fn memory_max(mem: Mem) -> String {
    format!("{}M", mem.mib_value())
}

fn memory_swap_max(mem: Mem) -> String {
    let half = u64::from(mem.mib_value()) / 2;
    let swap = half.clamp(32, 256);
    format!("{swap}M")
}

fn container_unit(
    app: &App,
    header: &str,
    env_dir: &str,
    service_ports: &BTreeMap<&str, u16>,
) -> String {
    let mut unit = UnitWriter::new();
    unit.push(header.trim_end());

    unit.section("[Unit]");
    unit.field("Requires", &format!("{NETWORK}-network.service"));
    if app.kind == Kind::Web {
        unit.field("BindsTo", &format!("app-{}-bridge.service", app.name));
    }
    unit.field("After", &format!("{NETWORK}-network.service"));
    if let Some(deployment) = app.deployment_name() {
        if app.kind != Kind::Service {
            unit.field("PartOf", &format!("deployment-{deployment}.target"));
        }
    }

    let mut ready_targets = Vec::new();
    for link in &app.links {
        unit.field("After", &format!("app-{link}.service"));
        unit.field("Wants", &format!("app-{link}.service"));
        if let Some(port) = service_ports.get(link.as_str()) {
            ready_targets.push(format!("{link}:{port}"));
        }
    }
    unit.field(
        "StartLimitIntervalSec",
        if matches!(app.kind, Kind::Web | Kind::Service) {
            "0"
        } else {
            "300"
        },
    );

    unit.section("[Container]");
    unit.field("Image", app.image.as_str());
    unit.field("Network", NETWORK);
    unit.field("NetworkAlias", app.name.as_str());
    unit.field(
        "PodmanArgs",
        "--sysctl=net.ipv4.ip_unprivileged_port_start=0",
    );
    let host_port = app.port.container();
    let container_port = if app.exposes_route() {
        app.target_port.unwrap_or(host_port)
    } else {
        host_port
    };
    if app.exposes_route() {
        unit.field(
            "PublishPort",
            &format!("127.0.0.1:{host_port}:{container_port}"),
        );
    }
    if !app.command.is_empty() {
        unit.field(
            "Exec",
            &platform_domain::join_command(&app.command).replace('%', "%%"),
        );
    }
    unit.environment("PORT", &container_port.to_string());
    if app.kind.socket_activated() {
        unit.environment("SERVICE_URL", app.name.as_str());
    }
    for (key, target) in app.link_env() {
        unit.environment(&format!("{key}_HOST"), &target);
    }
    if app.env_file.is_some() {
        unit.field(
            "EnvironmentFile",
            &format!("{env_dir}/{}", app.env_file_name()),
        );
    }
    for (key, value) in &app.env {
        unit.environment(key, value);
    }
    for volume in &app.volumes {
        unit.field("Volume", &format!("{}:{}", volume.name, volume.path));
    }

    unit.section("[Service]");
    if !ready_targets.is_empty() {
        unit.field(
            "ExecStartPre",
            &readiness_gate(&ready_targets, app.cold_start_budget.secs_value()),
        );
    }
    unit.field("Slice", FLEET_SLICE);
    unit.field("MemoryHigh", &memory_high(app.mem));
    unit.field("MemoryMax", &memory_max(app.mem));
    unit.field("MemorySwapMax", &memory_swap_max(app.mem));
    unit.field("CPUQuota", &format!("{:.0}%", (app.cpu * 100.0).max(1.0)));
    unit.field("Restart", restart_policy(app.kind));
    unit.field("RestartSec", "2");
    unit.field("TimeoutStopSec", &STOP_GRACE_SECS.to_string());
    unit.field("KillSignal", "SIGTERM");
    unit.field("SuccessExitStatus", "137 143");

    unit.finish()
}

const STOP_GRACE_SECS: u64 = 20;

fn readiness_gate(targets: &[String], budget: u64) -> String {
    format!(
        "/opt/platform/bin/platformd wait-ready --timeout {budget} {}",
        targets.join(" ")
    )
}

struct UnitWriter(String);

impl UnitWriter {
    fn new() -> Self {
        UnitWriter(String::new())
    }

    fn push(&mut self, line: &str) {
        self.0.push_str(line);
        self.0.push('\n');
    }

    fn section(&mut self, name: &str) {
        self.push(name);
    }

    fn environment(&mut self, key: &str, value: &str) {
        let tainted = |text: &str| text.bytes().any(|byte| byte == b'\n' || byte == b'\r');
        if tainted(key) || tainted(value) {
            return;
        }
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%");
        let _ = writeln!(self.0, "Environment=\"{key}={escaped}\"");
    }

    fn field(&mut self, key: &str, value: &str) {
        let tainted = |text: &str| text.bytes().any(|byte| byte == b'\n' || byte == b'\r');
        if tainted(key) || tainted(value) {
            return;
        }
        let _ = writeln!(self.0, "{key}={value}");
    }

    fn finish(self) -> String {
        self.0
    }
}
