use platformd::reconcile::service_status::{has_flapped, FAILURE_THRESHOLD};
use platformd::state::{Lifecycle, State};

fn status(active: bool, restart_count: u32) -> platformd::reconcile::service_status::UnitStatus {
    platformd::reconcile::service_status::UnitStatus {
        active,
        restart_count,
    }
}

fn state_with(name: &str, lifecycle: Lifecycle) -> State {
    let mut state = State::default();
    state.workloads.insert(
        name.to_string(),
        platformd::state::WorkloadState {
            lifecycle,
            port: 8101,
            missing_env_file: None,
            since: 0,
        },
    );
    state
}

#[test]
fn flap_detection_requires_inactive_and_enough_restarts() {
    assert!(has_flapped(&status(false, FAILURE_THRESHOLD)));
    assert!(!has_flapped(&status(true, FAILURE_THRESHOLD)));
    assert!(!has_flapped(&status(false, FAILURE_THRESHOLD - 1)));
}

#[test]
fn active_unit_promotes_asleep_to_running() {
    let mut state = state_with("go-hello", Lifecycle::Asleep);
    let name = platform_core::Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &status(true, 0), 10);
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));
    assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Running);
}

#[test]
fn inactive_unit_returns_running_to_asleep() {
    let mut state = state_with("go-hello", Lifecycle::Running);
    let name = platform_core::Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &status(false, 0), 20);
    assert_eq!(transitions[0].to, Some(Lifecycle::Asleep));
}

#[test]
fn flapping_unit_becomes_failed() {
    let mut state = state_with("go-hello", Lifecycle::Running);
    let name = platform_core::Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &status(false, FAILURE_THRESHOLD), 30);
    assert_eq!(transitions[0].to, Some(Lifecycle::Failed));
    assert!(transitions[0].reason.contains("restarts"));
}

#[test]
fn failed_unit_recovers_to_running() {
    let mut state = state_with("go-hello", Lifecycle::Failed);
    let name = platform_core::Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &status(true, FAILURE_THRESHOLD), 40);
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));
}

#[test]
fn stable_states_produce_no_transitions() {
    let name = platform_core::Name::new("go-hello").unwrap();
    for (lifecycle, unit) in [
        (Lifecycle::Asleep, status(false, 0)),
        (Lifecycle::Running, status(true, 0)),
    ] {
        let mut state = state_with("go-hello", lifecycle);
        assert!(
            state.observe(&name, &unit, 50).is_empty(),
            "{lifecycle:?} with active={} should be stable",
            unit.active
        );
    }
}
