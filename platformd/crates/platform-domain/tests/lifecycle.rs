use platform_domain::{
    has_flapped, next_from_readiness, next_from_status, Kind, Lifecycle, Readiness, UnitStatus,
    FAILURE_THRESHOLD,
};
use std::path::PathBuf;

fn serving() -> UnitStatus {
    UnitStatus {
        active: true,
        activating: false,
        frozen: false,
        restart_count: 0,
    }
}

fn starting() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: true,
        frozen: false,
        restart_count: 0,
    }
}

fn stopped() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: 0,
    }
}

fn frozen() -> UnitStatus {
    UnitStatus {
        active: true,
        activating: false,
        frozen: true,
        restart_count: 0,
    }
}

fn flapping() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: FAILURE_THRESHOLD,
    }
}

fn next_status(current: Lifecycle, status: &UnitStatus) -> Option<Lifecycle> {
    next_from_status(status, current, Kind::Web)
}

#[test]
fn flap_detection_requires_inactive_and_enough_restarts() {
    assert!(has_flapped(&flapping()));
    let mut serving_but_restarted = serving();
    serving_but_restarted.restart_count = FAILURE_THRESHOLD;
    assert!(!has_flapped(&serving_but_restarted));
    let mut few = flapping();
    few.restart_count = FAILURE_THRESHOLD - 1;
    assert!(!has_flapped(&few));
}

#[test]
fn a_starting_container_reads_as_waking_not_asleep() {
    assert_eq!(
        next_status(Lifecycle::Asleep, &starting()),
        Some(Lifecycle::Waking),
        "a cold start must not still claim to be asleep"
    );
}

#[test]
fn waking_stays_waking_while_the_unit_starts() {
    assert_eq!(
        next_status(Lifecycle::Waking, &starting()),
        None,
        "no transition while still starting"
    );
}

#[test]
fn waking_becomes_running_once_the_unit_serves() {
    assert_eq!(
        next_status(Lifecycle::Waking, &serving()),
        Some(Lifecycle::Running)
    );
}

#[test]
fn waking_falls_back_to_asleep_when_the_start_aborts() {
    assert_eq!(
        next_status(Lifecycle::Waking, &stopped()),
        Some(Lifecycle::Asleep)
    );
}

#[test]
fn active_unit_promotes_asleep_to_running() {
    assert_eq!(
        next_status(Lifecycle::Asleep, &serving()),
        Some(Lifecycle::Running)
    );
}

#[test]
fn a_stopped_unit_returns_running_to_asleep() {
    assert_eq!(
        next_status(Lifecycle::Running, &stopped()),
        Some(Lifecycle::Asleep)
    );
}

#[test]
fn a_frozen_unit_reads_as_frozen() {
    assert_eq!(
        next_status(Lifecycle::Running, &frozen()),
        Some(Lifecycle::Frozen)
    );
    assert_eq!(next_status(Lifecycle::Frozen, &frozen()), None);
    assert_eq!(
        next_status(Lifecycle::Frozen, &serving()),
        Some(Lifecycle::Running)
    );
}

#[test]
fn flapping_unit_becomes_failed() {
    assert_eq!(
        next_status(Lifecycle::Running, &flapping()),
        Some(Lifecycle::Failed)
    );
}

#[test]
fn auto_restarting_unit_past_threshold_becomes_failed() {
    let crash_looping = UnitStatus {
        active: false,
        activating: true,
        frozen: false,
        restart_count: FAILURE_THRESHOLD,
    };
    assert_eq!(
        next_status(Lifecycle::Waking, &crash_looping),
        Some(Lifecycle::Failed)
    );
    assert_eq!(
        next_status(Lifecycle::Running, &crash_looping),
        Some(Lifecycle::Failed)
    );
}

#[test]
fn failed_unit_recovers_to_running() {
    assert_eq!(
        next_status(Lifecycle::Failed, &serving()),
        Some(Lifecycle::Running)
    );
}

#[test]
fn stable_states_produce_no_transitions() {
    assert_eq!(next_status(Lifecycle::Asleep, &stopped()), None);
    assert_eq!(next_status(Lifecycle::Running, &serving()), None);
    assert_eq!(next_status(Lifecycle::Failed, &flapping()), None);
    assert_eq!(next_status(Lifecycle::Unconfigured, &stopped()), None);
}

#[test]
fn a_stopped_service_is_not_a_failure() {
    assert_eq!(
        next_from_status(&stopped(), Lifecycle::Running, Kind::Service),
        Some(Lifecycle::Stopped),
        "a deliberate stop must not be reported as a crash"
    );
}

#[test]
fn ready_web_sleeps_and_ready_services_run() {
    assert_eq!(
        next_from_readiness(&Readiness::Ready, None, Kind::Web),
        Some(Lifecycle::Asleep)
    );
    assert_eq!(
        next_from_readiness(&Readiness::Ready, None, Kind::Service),
        Some(Lifecycle::Running)
    );
    assert_eq!(
        next_from_readiness(&Readiness::Ready, None, Kind::Job),
        Some(Lifecycle::Running)
    );
}

#[test]
fn ready_keeps_a_settled_workload_where_it_is() {
    for current in [
        Lifecycle::Waking,
        Lifecycle::Running,
        Lifecycle::Frozen,
        Lifecycle::Asleep,
        Lifecycle::Stopped,
    ] {
        assert_eq!(
            next_from_readiness(&Readiness::Ready, Some(current), Kind::Service),
            None,
            "{current:?} must not be restarted by a reconcile"
        );
    }
}

#[test]
fn a_failed_workload_recovers_from_readiness() {
    assert_eq!(
        next_from_readiness(&Readiness::Ready, Some(Lifecycle::Failed), Kind::Service),
        Some(Lifecycle::Running)
    );
}

#[test]
fn a_missing_env_file_sends_a_workload_to_unconfigured() {
    let missing = Readiness::MissingEnvFile {
        path: PathBuf::from("/x.env"),
        reason: "missing".into(),
    };
    assert_eq!(
        next_from_readiness(&missing, Some(Lifecycle::Running), Kind::Web),
        Some(Lifecycle::Unconfigured)
    );
    assert_eq!(
        next_from_readiness(&missing, Some(Lifecycle::Unconfigured), Kind::Web),
        None
    );
}
