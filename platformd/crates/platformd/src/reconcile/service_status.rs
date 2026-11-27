use platform_core::Name;
use std::process::Command;

pub const FAILURE_WINDOW_SECS: u64 = 300;
pub const FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitStatus {
    pub active: bool,
    pub activating: bool,
    pub bridge_active: bool,
    pub restart_count: u32,
}

impl UnitStatus {
    /// Only web workloads get a bridge unit, so only they need one to serve.
    /// A service or job is serving once its container is active.
    pub fn serving(&self, kind: platform_core::Kind) -> bool {
        self.active && (self.bridge_active || !kind.sleeps())
    }
}

pub fn inspect(name: &Name) -> Result<UnitStatus, String> {
    let state = run(&["--user", "is-active", &format!("app-{name}.service")])?;
    let bridge = run(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
    let restarts = run(&[
        "--user",
        "show",
        &format!("app-{name}.service"),
        "--property=NRestarts",
        "--value",
    ])?;
    Ok(parse_status(&state, &bridge, &restarts))
}

pub fn parse_status(unit_stdout: &str, bridge_stdout: &str, restarts_stdout: &str) -> UnitStatus {
    let unit = unit_stdout.trim();
    UnitStatus {
        active: unit == "active",
        activating: unit == "activating",
        bridge_active: bridge_stdout.trim() == "active",
        restart_count: restarts_stdout.trim().parse().unwrap_or(0),
    }
}

pub fn has_flapped(status: &UnitStatus) -> bool {
    !status.active && !status.activating && status.restart_count >= FAILURE_THRESHOLD
}

pub fn bridge_is_active(name: &Name) -> Result<bool, String> {
    let output = run(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
    Ok(output.trim() == "active")
}

fn run(args: &[&str]) -> Result<String, String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("systemctl: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_active_state() {
        assert!(parse_status("active\n", "active\n", "0").serving(platform_core::Kind::Web));
        assert!(!parse_status("inactive\n", "inactive\n", "0").active);
        assert!(!parse_status("failed\n", "inactive\n", "0").active);
    }

    #[test]
    fn a_starting_unit_is_activating_not_active() {
        let status = parse_status("activating\n", "active\n", "0");
        assert!(status.activating);
        assert!(!status.active);
        assert!(
            !has_flapped(&status),
            "a unit still starting has not failed"
        );
    }

    #[test]
    fn a_running_container_without_a_bridge_is_not_serving() {
        let status = parse_status("active\n", "inactive\n", "0");
        assert!(status.active);
        assert!(!status.serving(platform_core::Kind::Web));
        assert!(
            status.serving(platform_core::Kind::Service),
            "a service has no bridge unit and serves on active alone"
        );
    }

    #[test]
    fn an_unparseable_restart_count_is_treated_as_zero() {
        assert_eq!(parse_status("active", "active", "").restart_count, 0);
        assert_eq!(parse_status("active", "active", "garbage").restart_count, 0);
    }

    #[test]
    fn a_flapping_unit_needs_inactivity_and_enough_restarts() {
        let flapped = UnitStatus {
            active: false,
            activating: false,
            bridge_active: false,
            restart_count: FAILURE_THRESHOLD,
        };
        assert!(has_flapped(&flapped));

        let still_active = UnitStatus {
            active: true,
            activating: false,
            bridge_active: true,
            restart_count: FAILURE_THRESHOLD,
        };
        assert!(!has_flapped(&still_active), "a serving unit has not failed");

        let few = UnitStatus {
            active: false,
            activating: false,
            bridge_active: false,
            restart_count: FAILURE_THRESHOLD - 1,
        };
        assert!(!has_flapped(&few));
    }
}
