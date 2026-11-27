use platform_core::App;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub struct Units {
    pub socket: String,
    pub bridge: String,
    pub container: String,
}

impl Units {
    pub fn contents(&self) -> [&str; 3] {
        [
            self.socket.as_str(),
            self.bridge.as_str(),
            self.container.as_str(),
        ]
    }

    pub fn files(&self, name: &platform_core::Name) -> Vec<(String, String)> {
        vec![
            (format!("app-{name}.socket"), self.socket.clone()),
            (format!("app-{name}-bridge.service"), self.bridge.clone()),
            (format!("app-{name}.container"), self.container.clone()),
        ]
    }
}

pub fn render(app: &App, commit: &str) -> Units {
    let header = format!("# rendered by platformd from apps.yaml @ {commit}; do not edit\n");
    Units {
        socket: socket_unit(app, &header),
        bridge: bridge_unit(app, &header),
        container: container_unit(app, &header),
    }
}

fn socket_unit(app: &App, header: &str) -> String {
    format!(
        "{header}[Socket]\n\
         ListenStream=127.0.0.1:{port}\n\
         Accept=no\n\
         Service=app-{name}-bridge.service\n",
        port = app.port.get(),
        name = app.name
    )
}

fn bridge_unit(app: &App, header: &str) -> String {
    format!(
        "{header}[Unit]\n\
         Wants=app-{name}.service\n\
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
    unit.field("BindsTo", &format!("app-{}-bridge.service", app.name));
    unit.field("After", &format!("app-{}-bridge.service", app.name));
    // A socket-triggered wake is a normal part of running here: stop and start
    // alternate every idle period. Counting those against StartLimitBurst
    // latches the unit permanently after three idle cycles, so the limit is off;
    // crash-loop policy belongs to platformd, which watches NRestarts.
    unit.field("StartLimitIntervalSec", "0");

    unit.section("[Container]");
    unit.field("Image", app.image.as_str());
    unit.field(
        "PublishPort",
        &format!("127.0.0.1:{port}:{port}", port = app.port.container()),
    );
    unit.field("Environment", &format!("PORT={}", app.port.container()));
    if app.env_file.is_some() {
        unit.field(
            "EnvironmentFile",
            &format!("%h/.config/apps/{}", app.env_file_name()),
        );
    }
    for (key, value) in &app.env {
        unit.field("Environment", &format!("{key}={value}"));
    }
    for volume in &app.volumes {
        unit.field("Volume", &format!("{}:{}", volume.name, volume.path));
    }

    unit.section("[Service]");
    unit.field("MemoryMax", &app.mem.systemd_value());
    unit.field("CPUQuota", &format!("{:.0}%", app.cpu * 100.0));
    unit.field("Restart", "on-failure");
    unit.field("RestartSec", "2");
    unit.field("TimeoutStopSec", &STOP_GRACE_SECS.to_string());
    unit.field("KillSignal", "SIGTERM");
    unit.field("SuccessExitStatus", "137 143");

    unit.finish()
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

    fn field(&mut self, key: &str, value: &str) {
        let _ = writeln!(self.0, "{key}={value}");
    }

    fn finish(self) -> String {
        self.0
    }
}
