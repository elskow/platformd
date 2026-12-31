use platform_domain::{App, Health, Kind, Mem, Port};
use std::collections::BTreeMap;
use std::fmt::Write;

pub const NETWORK: &str = "app-network";
pub const FLEET_SLICE: &str = "app-fleet.slice";
pub const DEFAULT_ENV_DIR: &str = "%h/.config/apps";

#[derive(Debug, Clone, PartialEq)]
pub struct Units {
    pub container: String,
}

impl Units {
    pub fn contents(&self) -> Vec<&str> {
        vec![self.container.as_str()]
    }

    pub fn files(&self, name: &platform_domain::Name) -> Vec<(String, String)> {
        vec![(format!("app-{name}.container"), self.container.clone())]
    }
}

pub fn network_unit(revision: &str) -> String {
    let header = header(revision);
    format!("{header}[Unit]\nDescription=Workload network\n\n[Network]\nNetworkName={NETWORK}\nDriver=bridge\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceLimits {
    Enforced,
    Uncapped,
}

pub fn fleet_slice_unit(budget_mib: Option<u32>, revision: &str) -> String {
    let header = header(revision);
    match budget_mib {
        Some(budget_mib) => {
            let high = (u64::from(budget_mib) * 90 / 100)
                .max(64)
                .min(u64::from(budget_mib));
            format!(
                "{header}[Unit]\nDescription=platformd workload fleet memory slice\n\n[Slice]\nMemoryHigh={high}M\nMemoryMax={budget_mib}M\n"
            )
        }
        None => {
            format!(
                "{header}[Unit]\nDescription=platformd workload fleet memory slice\n\n[Slice]\n"
            )
        }
    }
}

pub fn deployment_target(revision: &str, deployment: &str, members: &[&App]) -> String {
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
    let slot = app
        .exposes_route()
        .then(|| Port::new(8100).expect("valid default slot"));
    render_with_links(
        app,
        revision,
        env_dir,
        &BTreeMap::new(),
        &BTreeMap::new(),
        slot,
    )
}

pub fn render_with_links(
    app: &App,
    revision: &str,
    env_dir: &str,
    service_ports: &BTreeMap<&str, u16>,
    link_ports: &BTreeMap<&str, u16>,
    host_slot: Option<Port>,
) -> Units {
    render_with_limits(
        app,
        revision,
        env_dir,
        service_ports,
        link_ports,
        host_slot,
        ResourceLimits::Enforced,
    )
}

pub fn render_with_limits(
    app: &App,
    revision: &str,
    env_dir: &str,
    service_ports: &BTreeMap<&str, u16>,
    link_ports: &BTreeMap<&str, u16>,
    host_slot: Option<Port>,
    limits: ResourceLimits,
) -> Units {
    let header = header(revision);
    Units {
        container: container_unit(
            app,
            &header,
            env_dir,
            service_ports,
            link_ports,
            host_slot,
            limits,
        ),
    }
}

pub fn service_ports<'a>(apps: impl IntoIterator<Item = &'a App>) -> BTreeMap<&'a str, u16> {
    apps.into_iter()
        .filter(|app| app.kind == Kind::Service && app.health != Health::None)
        .filter_map(|app| app.port.map(|port| (app.name.as_str(), port)))
        .collect()
}

pub fn link_ports<'a>(apps: impl IntoIterator<Item = &'a App>) -> BTreeMap<&'a str, u16> {
    apps.into_iter()
        .filter_map(|app| app.container_port().map(|port| (app.name.as_str(), port)))
        .collect()
}

fn header(revision: &str) -> String {
    format!("# rendered by platformd from apps.yaml @ {revision}; do not edit\n")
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
    link_ports: &BTreeMap<&str, u16>,
    host_slot: Option<Port>,
    limits: ResourceLimits,
) -> String {
    let mut unit = UnitWriter::new();
    unit.push(header.trim_end());

    unit.section("[Unit]");
    unit.field("Requires", &format!("{NETWORK}-network.service"));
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
    if app.image.is_local() {
        unit.field("Pull", "never");
    }
    unit.field("Network", NETWORK);
    unit.field("NetworkAlias", app.name.as_str());
    harden_container(&mut unit);
    unit.field(
        "PodmanArgs",
        "--sysctl=net.ipv4.ip_unprivileged_port_start=0",
    );
    if app.exposes_route() {
        let container_port = app
            .container_port()
            .unwrap_or(platform_domain::DEFAULT_WEB_PORT);
        if let Some(slot) = host_slot {
            unit.field(
                "PublishPort",
                &format!("127.0.0.1:{}:{container_port}", slot.container()),
            );
        }
        unit.environment("PORT", &container_port.to_string());
    } else if app.kind == Kind::Service {
        if let Some(port) = app.port {
            unit.environment("PORT", &port.to_string());
        }
    }
    if !app.command.is_empty() {
        unit.field(
            "Exec",
            &platform_domain::join_command(&app.command).replace('%', "%%"),
        );
    }
    if app.kind.auto_sleeps() {
        unit.environment("SERVICE_URL", app.name.as_str());
    }
    for link in &app.links {
        let key = app.link_env_key(link);
        unit.environment(&format!("{key}_HOST"), link.as_str());
        if let Some(port) = link_ports.get(link.as_str()) {
            unit.environment(&format!("{key}_PORT"), &port.to_string());
        }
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
    apply_resource_limits(&mut unit, app, limits);
    unit.field("Restart", restart_policy(app.kind));
    unit.field("RestartSec", "2");
    unit.field("TimeoutStopSec", &STOP_GRACE_SECS.to_string());
    unit.field("KillSignal", "SIGTERM");
    unit.field("SuccessExitStatus", "137 143");

    unit.finish()
}

const STOP_GRACE_SECS: u64 = 20;

fn harden_container(unit: &mut UnitWriter) {
    unit.field("NoNewPrivileges", "true");
    unit.field("DropCapability", "NET_RAW");
    unit.field("PidsLimit", "256");
}

fn apply_resource_limits(unit: &mut UnitWriter, app: &App, limits: ResourceLimits) {
    if limits == ResourceLimits::Enforced {
        unit.field("MemoryHigh", &memory_high(app.mem));
        unit.field("MemoryMax", &memory_max(app.mem));
        unit.field("MemorySwapMax", &memory_swap_max(app.mem));
        unit.field("CPUQuota", &format!("{:.0}%", (app.cpu * 100.0).max(1.0)));
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app(image: &str) -> App {
        serde_yaml::from_str(&format!("name: prospectus-web\nimage: {image}\n")).unwrap()
    }

    #[test]
    fn local_images_emit_pull_never_and_remote_digests_do_not() {
        let hex = "a".repeat(64);
        let local = render(
            &sample_app(&format!("localhost/platformd/prospectus-web:{hex}")),
            "rev1",
        );
        assert!(
            local.container.contains(&format!(
                "Image=localhost/platformd/prospectus-web:{hex}\nPull=never\n"
            )),
            "{}",
            local.container
        );

        let remote = render(
            &sample_app(&format!("ghcr.io/acme/web@sha256:{hex}")),
            "rev1",
        );
        assert!(!remote.container.contains("Pull="), "{}", remote.container);
    }

    #[test]
    fn uncapped_limits_omit_memory_and_cpu_caps_but_keep_hardening() {
        let hex = "a".repeat(64);
        let app = sample_app(&format!("ghcr.io/acme/web@sha256:{hex}"));
        let units = render_with_limits(
            &app,
            "rev1",
            DEFAULT_ENV_DIR,
            &BTreeMap::new(),
            &BTreeMap::new(),
            None,
            ResourceLimits::Uncapped,
        );
        assert!(
            !units.container.contains("MemoryHigh="),
            "{}",
            units.container
        );
        assert!(
            !units.container.contains("MemoryMax="),
            "{}",
            units.container
        );
        assert!(
            !units.container.contains("MemorySwapMax="),
            "{}",
            units.container
        );
        assert!(
            !units.container.contains("CPUQuota="),
            "{}",
            units.container
        );
        assert!(units.container.contains("NoNewPrivileges=true"));
        assert!(units.container.contains("DropCapability=NET_RAW"));
        assert!(units.container.contains("PidsLimit=256"));
        let slice = fleet_slice_unit(None, "rev1");
        assert!(!slice.contains("MemoryHigh="), "{slice}");
        assert!(!slice.contains("MemoryMax="), "{slice}");
    }
}
