use super::port::{Activation, ActivationError, DeploymentAction};
use platform_domain::{Name, UnitStatus};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Default, Clone, Copy)]
pub struct Systemd;

impl Systemd {
    pub fn new() -> Self {
        Systemd
    }

    fn start_all(units: Vec<String>) -> Result<(), ActivationError> {
        let mut command = Command::new("systemctl");
        command.args(["--user", "start"]);
        for unit in units {
            command.arg(unit);
        }
        run(&mut command)
    }
}

impl Activation for Systemd {
    fn daemon_reload(&self) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "daemon-reload"]))
    }

    fn ensure_network(&self) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "start",
            &format!("{}-network.service", crate::runtime::units::NETWORK),
        ]))
    }

    fn start_unit(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.service")]))
    }

    fn restart_unit(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "restart", &format!("app-{name}.service")]))
    }

    fn start_units(&self, names: &[Name]) -> Vec<(Name, ActivationError)> {
        if names.is_empty() {
            return Vec::new();
        }
        let units = names
            .iter()
            .map(|name| format!("app-{name}.service"))
            .collect();
        match Self::start_all(units) {
            Ok(()) => Vec::new(),
            Err(_) => names
                .iter()
                .filter_map(|name| {
                    self.start_unit(name)
                        .err()
                        .map(|source| (name.clone(), source))
                })
                .collect(),
        }
    }

    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.service")]))
    }

    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "reset-failed",
            &format!("app-{name}.service"),
            &format!("app-{name}-bridge.service"),
        ]))
    }

    fn enable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        let socket = format!("app-{name}.socket");
        if is_active(&socket) {
            return Ok(());
        }
        let _ = run(Command::new("systemctl").args([
            "--user",
            "stop",
            &format!("app-{name}-bridge.service"),
        ]));
        run(Command::new("systemctl").args(["--user", "start", &socket]))
    }

    fn disable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        let _ =
            run(Command::new("systemctl").args(["--user", "stop", &format!("app-{name}.socket")]));
        run(Command::new("systemctl").args([
            "--user",
            "stop",
            &format!("app-{name}-bridge.service"),
        ]))
    }

    fn ensure_socket(&self, name: &Name) -> Result<(), ActivationError> {
        if wake_path_ready(name) {
            return Ok(());
        }
        run(Command::new("systemctl").args(["--user", "start", &format!("app-{name}.socket")]))
    }

    fn ensure_sockets(&self, names: &[Name]) -> Vec<(Name, ActivationError)> {
        let pending: Vec<&Name> = names.iter().filter(|name| !wake_path_ready(name)).collect();
        if pending.is_empty() {
            return Vec::new();
        }
        let units = pending
            .iter()
            .map(|name| format!("app-{name}.socket"))
            .collect();
        match Self::start_all(units) {
            Ok(()) => Vec::new(),
            Err(_) => pending
                .iter()
                .filter_map(|name| {
                    self.ensure_socket(name)
                        .err()
                        .map(|source| ((*name).clone(), source))
                })
                .collect(),
        }
    }

    fn restart_bridge(&self, name: &Name) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args([
            "--user",
            "restart",
            &format!("app-{name}-bridge.service"),
        ]))
    }

    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError> {
        let mut failure = None;
        for unit in [
            format!("app-{name}.socket"),
            format!("app-{name}-bridge.service"),
            format!("app-{name}.service"),
        ] {
            match run(Command::new("systemctl").args(["--user", "stop", &unit])) {
                Ok(()) => {}
                Err(ActivationError::Failed { stderr })
                    if stderr.contains("not loaded") || stderr.contains("not found") => {}
                Err(error) => failure = Some(error),
            }
        }
        failure.map_or(Ok(()), Err)
    }

    fn control_deployment(
        &self,
        unit: &str,
        action: DeploymentAction,
    ) -> Result<(), ActivationError> {
        run(Command::new("systemctl").args(["--user", action.as_systemctl(), unit]))
    }

    fn start_deployments(&self, deployments: &[String]) -> Vec<(String, ActivationError)> {
        if deployments.is_empty() {
            return Vec::new();
        }
        let units = deployments
            .iter()
            .map(|deployment| format!("deployment-{deployment}.target"))
            .collect();
        match Self::start_all(units) {
            Ok(()) => Vec::new(),
            Err(_) => deployments
                .iter()
                .filter_map(|deployment| {
                    let unit = format!("deployment-{deployment}.target");
                    self.control_deployment(&unit, DeploymentAction::Start)
                        .err()
                        .map(|source| (deployment.clone(), source))
                })
                .collect(),
        }
    }

    fn inspect(&self, name: &Name) -> Result<UnitStatus, ActivationError> {
        let state = run_output(&["--user", "is-active", &format!("app-{name}.service")])?;
        let bridge = run_output(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
        let restarts = run_output(&[
            "--user",
            "show",
            &format!("app-{name}.service"),
            "--property=NRestarts",
            "--value",
        ])?;
        Ok(parse(&state, &bridge, &restarts))
    }

    fn inspect_many(&self, names: &[Name]) -> Vec<(Name, UnitStatus)> {
        if names.is_empty() {
            return Vec::new();
        }

        let mut args: Vec<String> = vec![
            "--user".into(),
            "show".into(),
            "--property=Id".into(),
            "--property=ActiveState".into(),
            "--property=NRestarts".into(),
        ];
        for name in names {
            args.push(format!("app-{name}.service"));
            args.push(format!("app-{name}-bridge.service"));
        }
        match run_output_owned(&args) {
            Ok(raw) => assemble(names, &raw),

            Err(_) => names
                .iter()
                .filter_map(|name| self.inspect(name).ok().map(|status| (name.clone(), status)))
                .collect(),
        }
    }

    fn bridge_is_active(&self, name: &Name) -> Result<bool, ActivationError> {
        let output = run_output(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
        Ok(output.trim() == "active")
    }

    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget: Duration,
    ) -> Result<Duration, ActivationError> {
        probe_health(container_port, path, budget.as_secs())
    }
}

fn wake_path_ready(name: &Name) -> bool {
    is_active(&format!("app-{name}.socket")) || is_active(&format!("app-{name}-bridge.service"))
}

fn probe_health(
    container_port: u16,
    path: &str,
    budget_secs: u64,
) -> Result<std::time::Duration, ActivationError> {
    let started = std::time::Instant::now();
    let deadline = std::time::Duration::from_secs(budget_secs);
    let target = format!("127.0.0.1:{container_port}");
    let mut last_error = String::from("cold start budget elapsed");

    while started.elapsed() < deadline {
        match std::net::TcpStream::connect(&target) {
            Ok(mut stream) => {
                use std::io::{Read, Write};
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let request =
                    format!("GET {path} HTTP/1.1\r\nHost: {target}\r\nConnection: close\r\n\r\n");
                if stream.write_all(request.as_bytes()).is_ok() {
                    let mut response = String::new();
                    if stream.read_to_string(&mut response).is_ok() {
                        if let Some(status) = parse_status(&response) {
                            if (200..300).contains(&status) {
                                return Ok(started.elapsed());
                            }
                            last_error = format!("status {status}");
                        }
                    }
                }
            }
            Err(e) => last_error = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(ActivationError::Failed {
        stderr: format!("health probe failed: {last_error}"),
    })
}

fn parse_status(response: &str) -> Option<u16> {
    response
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn is_active(unit: &str) -> bool {
    run_output(&["--user", "is-active", unit]).is_ok_and(|out| out.trim() == "active")
}

fn run_output_owned(args: &[String]) -> Result<String, ActivationError> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(ActivationError::Spawn)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse(unit: &str, bridge: &str, restarts: &str) -> UnitStatus {
    let unit = unit.trim();
    UnitStatus {
        active: unit == "active",
        activating: unit == "activating",
        bridge_active: bridge.trim() == "active",
        restart_count: restarts.trim().parse().unwrap_or(0),
    }
}

fn assemble(names: &[Name], raw: &str) -> Vec<(Name, UnitStatus)> {
    let mut states: std::collections::BTreeMap<&str, (&str, u32)> =
        std::collections::BTreeMap::new();
    let mut id: Option<&str> = None;
    let mut active: Option<&str> = None;
    let mut restarts: u32 = 0;
    for line in raw.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if let (Some(id), Some(active)) = (id.take(), active.take()) {
                states.insert(id, (active, restarts));
            }
            restarts = 0;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "Id" => id = Some(value),
            "ActiveState" => active = Some(value),
            "NRestarts" => restarts = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for name in names {
        let service = format!("app-{name}.service");
        let bridge = format!("app-{name}-bridge.service");
        let (Some((active, restarts)), Some((bridge, _))) =
            (states.get(service.as_str()), states.get(bridge.as_str()))
        else {
            continue;
        };
        out.push((
            name.clone(),
            UnitStatus {
                active: *active == "active",
                activating: *active == "activating",
                bridge_active: *bridge == "active",
                restart_count: *restarts,
            },
        ));
    }
    out
}

fn run_output(args: &[&str]) -> Result<String, ActivationError> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(ActivationError::Spawn)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run(command: &mut Command) -> Result<(), ActivationError> {
    let output = command.output().map_err(ActivationError::Spawn)?;
    if output.status.success() {
        return Ok(());
    }
    Err(ActivationError::Failed {
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_domain::{has_flapped, Kind};

    fn name(raw: &str) -> Name {
        Name::new(raw).expect("fixture: a valid workload name")
    }

    fn show(blocks: &[(&str, &str, u32)]) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        for (id, state, restarts) in blocks {
            let _ = write!(
                out,
                "Id={id}\nActiveState={state}\nNRestarts={restarts}\n\n"
            );
        }
        out
    }

    const REAL_TRANSCRIPT: &str = "NRestarts=0\nId=app-e2e-db.service\nActiveState=active\n\
                                   \nNRestarts=0\nId=app-e2e-db-bridge.service\nActiveState=inactive\n\n";

    #[test]
    fn the_real_systemd_transcript_maps_to_one_status() {
        let observed = assemble(&[name("e2e-db")], REAL_TRANSCRIPT);
        assert_eq!(observed.len(), 1, "one workload in, one status out");
        let (observed_name, status) = &observed[0];
        assert_eq!(observed_name.as_str(), "e2e-db");
        assert!(status.active, "the service is active");
        assert!(!status.bridge_active, "the bridge is inactive");
        assert_eq!(status.restart_count, 0);
    }
    #[test]
    fn units_nobody_asked_for_are_ignored() {
        let observed = assemble(&[name("other-app")], REAL_TRANSCRIPT);
        assert!(
            observed.is_empty(),
            "the transcript names e2e-db, not other-app"
        );
    }

    #[test]
    fn a_service_and_its_bridge_become_one_status() {
        let raw = show(&[
            ("app-go-hello.service", "active", 2),
            ("app-go-hello-bridge.service", "active", 0),
        ]);
        let observed = assemble(&[name("go-hello")], &raw);
        assert_eq!(observed.len(), 1, "one workload, one status");
        let (observed_name, status) = &observed[0];
        assert_eq!(observed_name.as_str(), "go-hello");
        assert!(status.active && status.bridge_active);
        assert_eq!(status.restart_count, 2);
    }

    #[test]
    fn an_activating_unit_is_not_reported_as_active() {
        let raw = show(&[
            ("app-go-hello.service", "activating", 0),
            ("app-go-hello-bridge.service", "active", 0),
        ]);
        let status = &assemble(&[name("go-hello")], &raw)[0].1;
        assert!(!status.active, "activating is its own state");
        assert!(status.activating);
    }

    #[test]
    fn a_workload_missing_its_bridge_is_dropped() {
        let raw = show(&[("app-go-hello.service", "active", 0)]);
        assert!(
            assemble(&[name("go-hello")], &raw).is_empty(),
            "an absent bridge is unobservable, not inactive"
        );
    }

    #[test]
    fn blocks_are_matched_by_id_not_order() {
        let raw = show(&[
            ("app-web-b.service", "inactive", 1),
            ("app-web-b-bridge.service", "inactive", 0),
            ("app-web-a.service", "failed", 9),
            ("app-web-a-bridge.service", "active", 0),
        ]);
        let observed = assemble(&[name("web-a"), name("web-b")], &raw);
        assert_eq!(observed.len(), 2);
        assert_eq!(
            observed[0].0.as_str(),
            "web-a",
            "output follows the request order, not the transcript order"
        );
        assert_eq!(observed[0].1.restart_count, 9);
        assert!(!observed[1].1.active, "web-b is not active");
    }

    #[test]
    fn parses_the_active_state() {
        assert!(parse("active\n", "active\n", "0").serving(Kind::Web));
        assert!(!parse("inactive\n", "inactive\n", "0").active);
        assert!(!parse("failed\n", "inactive\n", "0").active);
    }

    #[test]
    fn a_service_serves_without_a_bridge() {
        let status = parse("active\n", "inactive\n", "0");
        assert!(!status.serving(Kind::Web));
        assert!(
            status.serving(Kind::Service),
            "a service has no bridge unit and serves on active alone"
        );
    }

    #[test]
    fn a_starting_unit_is_activating_not_active() {
        let status = parse("activating\n", "active\n", "0");
        assert!(status.activating);
        assert!(!status.active);
        assert!(
            !has_flapped(&status),
            "a unit still starting has not failed"
        );
    }

    #[test]
    fn an_unparseable_restart_count_is_treated_as_zero() {
        assert_eq!(parse("active", "active", "").restart_count, 0);
        assert_eq!(parse("active", "active", "garbage").restart_count, 0);
    }
}
