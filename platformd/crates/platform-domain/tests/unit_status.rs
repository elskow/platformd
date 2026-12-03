use platform_domain::unit_status::{has_flapped, UnitStatus, FAILURE_THRESHOLD};
use platform_domain::Kind;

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
