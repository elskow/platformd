//! The observable state of one workload's systemd units, and the rules that
//! read it. Pure: it takes strings and returns decisions, so the lifecycle
//! transitions are testable with no systemd, no podman and no home directory.

use crate::Kind;

pub const FAILURE_WINDOW_SECS: u64 = 300;
pub const FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnitStatus {
    pub active: bool,
    pub activating: bool,
    pub bridge_active: bool,
    pub restart_count: u32,
}

impl UnitStatus {
    /// Only web workloads get a bridge unit, so only they need one to serve.
    /// A service or job is serving once its container is active.
    pub fn serving(&self, kind: Kind) -> bool {
        self.active && (self.bridge_active || !kind.sleeps())
    }

    /// Parse `systemctl is-active` for the unit, `systemctl is-active` for the
    /// bridge, and `systemctl show --property=NRestarts`.
    pub fn parse(unit: &str, bridge: &str, restarts: &str) -> Self {
        let unit = unit.trim();
        UnitStatus {
            active: unit == "active",
            activating: unit == "activating",
            bridge_active: bridge.trim() == "active",
            restart_count: restarts.trim().parse().unwrap_or(0),
        }
    }
}

pub fn has_flapped(status: &UnitStatus) -> bool {
    !status.active && !status.activating && status.restart_count >= FAILURE_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_active_state() {
        assert!(UnitStatus::parse("active\n", "active\n", "0").serving(Kind::Web));
        assert!(!UnitStatus::parse("inactive\n", "inactive\n", "0").active);
        assert!(!UnitStatus::parse("failed\n", "inactive\n", "0").active);
    }

    #[test]
    fn a_service_serves_without_a_bridge() {
        let status = UnitStatus::parse("active\n", "inactive\n", "0");
        assert!(!status.serving(Kind::Web));
        assert!(
            status.serving(Kind::Service),
            "a service has no bridge unit and serves on active alone"
        );
    }

    #[test]
    fn a_starting_unit_is_activating_not_active() {
        let status = UnitStatus::parse("activating\n", "active\n", "0");
        assert!(status.activating);
        assert!(!status.active);
        assert!(
            !has_flapped(&status),
            "a unit still starting has not failed"
        );
    }

    #[test]
    fn an_unparseable_restart_count_is_treated_as_zero() {
        assert_eq!(UnitStatus::parse("active", "active", "").restart_count, 0);
        assert_eq!(
            UnitStatus::parse("active", "active", "garbage").restart_count,
            0
        );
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
