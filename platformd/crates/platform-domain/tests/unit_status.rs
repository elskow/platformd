use platform_domain::unit_status::{has_flapped, UnitStatus, FAILURE_THRESHOLD};

#[test]
fn a_flapping_unit_needs_inactivity_and_enough_restarts() {
    let flapped = UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: FAILURE_THRESHOLD,
    };
    assert!(has_flapped(&flapped));

    let still_active = UnitStatus {
        active: true,
        activating: false,
        frozen: true,
        restart_count: FAILURE_THRESHOLD,
    };
    assert!(!has_flapped(&still_active), "a serving unit has not failed");

    let auto_restarting = UnitStatus {
        active: false,
        activating: true,
        frozen: false,
        restart_count: FAILURE_THRESHOLD,
    };
    assert!(
        has_flapped(&auto_restarting),
        "a unit stuck in activating (auto-restart) after repeated restarts has flapped"
    );

    let few = UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: FAILURE_THRESHOLD - 1,
    };
    assert!(!has_flapped(&few));
}
