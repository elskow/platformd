use platform_domain::{App, Health, Kind};
use std::fmt::Write;

pub const NETWORK: &str = "app-network";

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

pub fn network_unit(commit: &str) -> String {
    let header = header(commit);
    format!("{header}[Unit]\nDescription=Workload network\n\n[Network]\nNetworkName={NETWORK}\nDriver=bridge\n")
}

pub fn deployment_target(
    commit: &str,
    deployment: &str,
    members: &[&platform_domain::App],
) -> String {
    let mut body = String::new();
    body.push_str("[Unit]\n");
    let _ = writeln!(body, "Description=Deployment {deployment}");
    body.push('\n');
    let always_on = members
        .iter()
        .filter(|member| !member.kind.sleeps())
        .collect::<Vec<_>>();
    for member in &always_on {
        let _ = writeln!(body, "Requires=app-{}.service", member.name);
    }
    body.push('\n');
    for member in &always_on {
        let _ = writeln!(body, "After=app-{}.service", member.name);
    }
    format!("# rendered by platformd from apps.yaml @ {commit}; do not edit\n{body}")
}

pub fn render(app: &App, commit: &str) -> Units {
    let header = header(commit);
    let sleeps = app.kind.sleeps();
    Units {
        socket: sleeps.then(|| socket_unit(app, &header)),
        bridge: sleeps.then(|| bridge_unit(app, &header)),
        container: container_unit(app, &header),
    }
}

fn header(commit: &str) -> String {
    format!("# rendered by platformd from apps.yaml @ {commit}; do not edit\n")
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

fn container_unit(app: &App, header: &str) -> String {
    let mut unit = UnitWriter::new();
    unit.push(header.trim_end());

    unit.section("[Unit]");
    match app.kind {
        Kind::Web => unit.field("BindsTo", &format!("app-{}-bridge.service", app.name)),
        Kind::Service | Kind::Job => unit.field("Requires", &format!("{NETWORK}.network")),
    }
    unit.field("After", &format!("{NETWORK}.network"));
    if let Some(deployment) = app.deployment_name() {
        unit.field("PartOf", &format!("deployment-{deployment}.target"));
    }
    // A link is an ordering edge as well as an environment variable: the
    // provider starts first and stops last. `Wants` pulls it in when this unit
    // is started on its own (socket activation), where `After` alone would be a
    // no-op because the provider is not in that transaction.
    for link in &app.links {
        unit.field("After", &format!("app-{link}.service"));
        unit.field("Wants", &format!("app-{link}.service"));
    }
    unit.field(
        "StartLimitIntervalSec",
        if app.kind.sleeps() { "0" } else { "300" },
    );

    unit.section("[Container]");
    unit.field("Image", app.image.as_str());
    unit.field("Network", NETWORK);
    unit.field("NetworkAlias", app.name.as_str());
    if app.exposes_route() {
        unit.field(
            "PublishPort",
            &format!("127.0.0.1:{port}:{port}", port = app.port.container()),
        );
    }
    unit.environment("PORT", &app.port.container().to_string());
    if app.kind.sleeps() {
        unit.environment("SERVICE_URL", app.name.as_str());
    }
    for (key, target) in app.link_env() {
        unit.environment(&format!("{key}_HOST"), &target);
    }
    if app.env_file.is_some() {
        unit.field(
            "EnvironmentFile",
            &format!("%h/.config/apps/{}", app.env_file_name()),
        );
    }
    for (key, value) in &app.env {
        unit.environment(key, value);
    }
    for volume in &app.volumes {
        unit.field("Volume", &format!("{}:{}", volume.name, volume.path));
    }

    unit.section("[Service]");
    unit.field("MemoryMax", &app.mem.systemd_value());
    unit.field("CPUQuota", &format!("{:.0}%", app.cpu * 100.0));
    unit.field("Restart", app.kind.restart_policy());
    unit.field("RestartSec", "2");
    unit.field("TimeoutStopSec", &STOP_GRACE_SECS.to_string());
    unit.field("KillSignal", "SIGTERM");
    unit.field("SuccessExitStatus", "137 143");

    unit.finish()
}

pub fn probe_target(app: &App) -> Option<u16> {
    match app.health {
        Health::Http | Health::Tcp => Some(app.port.container()),
        Health::None => None,
    }
}

const STOP_GRACE_SECS: u64 = 20;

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

    /// `Environment=` needs quoting: systemd splits the value on whitespace, so
    /// `JAVA_OPTS=-Xmx1g -Dfoo=bar` would silently become `JAVA_OPTS=-Xmx1g`.
    fn environment(&mut self, key: &str, value: &str) {
        let tainted = |text: &str| text.bytes().any(|byte| byte == b'\n' || byte == b'\r');
        if tainted(key) || tainted(value) {
            return;
        }
        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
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
