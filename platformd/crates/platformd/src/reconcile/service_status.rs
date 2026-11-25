use platform_core::Name;
use std::process::Command;

pub const FAILURE_WINDOW_SECS: u64 = 300;
pub const FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitStatus {
    pub active: bool,
    pub restart_count: u32,
}

pub fn inspect(name: &Name) -> Result<UnitStatus, String> {
    let active = run(&["--user", "is-active", &format!("app-{name}.service")])?;
    let restarts = run(&[
        "--user",
        "show",
        &format!("app-{name}.service"),
        "--property=NRestarts",
        "--value",
    ])?;
    Ok(parse_status(&active, &restarts))
}

pub fn parse_status(active_stdout: &str, restarts_stdout: &str) -> UnitStatus {
    UnitStatus {
        active: active_stdout.trim() == "active",
        restart_count: restarts_stdout.trim().parse().unwrap_or(0),
    }
}

pub fn has_flapped(status: &UnitStatus) -> bool {
    !status.active && status.restart_count >= FAILURE_THRESHOLD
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
        assert!(parse_status("active\n", "0").active);
        assert!(!parse_status("inactive\n", "0").active);
        assert!(!parse_status("failed\n", "0").active);
        assert!(
            !parse_status("activating\n", "0").active,
            "a unit still starting is not active"
        );
    }

    #[test]
    fn an_unparseable_restart_count_is_treated_as_zero() {
        assert_eq!(parse_status("active", "").restart_count, 0);
        assert_eq!(parse_status("active", "garbage").restart_count, 0);
    }

    #[test]
    fn a_flapping_unit_needs_both_inactive_and_enough_restarts() {
        let flapped = UnitStatus {
            active: false,
            restart_count: FAILURE_THRESHOLD,
        };
        assert!(has_flapped(&flapped));

        let still_active = UnitStatus {
            active: true,
            restart_count: FAILURE_THRESHOLD,
        };
        assert!(!has_flapped(&still_active), "a serving unit has not failed");

        let few = UnitStatus {
            active: false,
            restart_count: FAILURE_THRESHOLD - 1,
        };
        assert!(!has_flapped(&few));
    }
}
