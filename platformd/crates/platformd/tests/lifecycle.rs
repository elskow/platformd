use platform_domain::{has_flapped, UnitStatus, FAILURE_THRESHOLD};
use platformd::runtime::workloads::{Lifecycle, State};

fn serving() -> UnitStatus {
    UnitStatus {
        active: true,
        activating: false,
        bridge_active: true,
        restart_count: 0,
    }
}

fn starting() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: true,
        bridge_active: true,
        restart_count: 0,
    }
}

fn stopped() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: false,
        bridge_active: false,
        restart_count: 0,
    }
}

fn container_without_bridge() -> UnitStatus {
    UnitStatus {
        active: true,
        activating: false,
        bridge_active: false,
        restart_count: 0,
    }
}

fn flapping() -> UnitStatus {
    UnitStatus {
        active: false,
        activating: false,
        bridge_active: false,
        restart_count: FAILURE_THRESHOLD,
    }
}

fn state_with(name: &str, lifecycle: Lifecycle) -> State {
    let mut state = State::default();
    state.workloads.insert(
        name.to_string(),
        platformd::runtime::workloads::WorkloadState {
            lifecycle,
            port: 8101,
            kind: platform_domain::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 0,
        },
    );
    state
}

fn observe(lifecycle: Lifecycle, status: &UnitStatus) -> (Vec<Lifecycle>, Lifecycle) {
    observe_kind(lifecycle, platform_domain::Kind::Web, status)
}

fn observe_kind(
    lifecycle: Lifecycle,
    kind: platform_domain::Kind,
    status: &UnitStatus,
) -> (Vec<Lifecycle>, Lifecycle) {
    let mut state = state_with("go-hello", lifecycle);
    state.workloads.get_mut("go-hello").expect("workload").kind = kind;
    let name = platform_domain::Name::new("go-hello").expect("fixture: go-hello is a valid name");
    let transitions = state.observe(&name, status, 10);
    (
        transitions.iter().filter_map(|t| t.to).collect(),
        state.workloads["go-hello"].lifecycle,
    )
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
    let (transitions, lifecycle) = observe(Lifecycle::Asleep, &starting());
    assert_eq!(
        transitions,
        vec![Lifecycle::Waking],
        "a cold start must not still claim to be asleep"
    );
    assert_eq!(lifecycle, Lifecycle::Waking);
}

#[test]
fn waking_stays_waking_while_the_unit_starts() {
    let (transitions, lifecycle) = observe(Lifecycle::Waking, &starting());
    assert!(transitions.is_empty(), "no transition while still starting");
    assert_eq!(lifecycle, Lifecycle::Waking);
}

#[test]
fn waking_becomes_running_once_the_bridge_serves() {
    let (transitions, lifecycle) = observe(Lifecycle::Waking, &serving());
    assert_eq!(transitions, vec![Lifecycle::Running]);
    assert_eq!(lifecycle, Lifecycle::Running);
}

#[test]
fn waking_falls_back_to_asleep_when_the_start_aborts() {
    let (transitions, _) = observe(Lifecycle::Waking, &stopped());
    assert_eq!(transitions, vec![Lifecycle::Asleep]);
}

#[test]
fn active_unit_promotes_asleep_to_running() {
    let (transitions, lifecycle) = observe(Lifecycle::Asleep, &serving());
    assert_eq!(transitions, vec![Lifecycle::Running]);
    assert_eq!(lifecycle, Lifecycle::Running);
}

#[test]
fn a_stopped_unit_returns_running_to_asleep() {
    let (transitions, _) = observe(Lifecycle::Running, &stopped());
    assert_eq!(transitions, vec![Lifecycle::Asleep]);
}

#[test]
fn a_container_alive_without_its_bridge_is_not_running() {
    let (transitions, lifecycle) = observe(Lifecycle::Running, &container_without_bridge());
    assert_eq!(
        transitions,
        vec![Lifecycle::Asleep],
        "a container with no bridge serves nothing"
    );
    assert_eq!(lifecycle, Lifecycle::Asleep);
}

#[test]
fn the_reason_names_the_bridge_when_it_is_the_cause() {
    let mut state = state_with("go-hello", Lifecycle::Running);
    let name = platform_domain::Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &container_without_bridge(), 10);
    assert!(
        transitions[0].reason.contains("bridge"),
        "reason was {:?}",
        transitions[0].reason
    );
}

#[test]
fn flapping_unit_becomes_failed() {
    let (transitions, lifecycle) = observe(Lifecycle::Running, &flapping());
    assert_eq!(transitions, vec![Lifecycle::Failed]);
    assert_eq!(lifecycle, Lifecycle::Failed);
}

#[test]
fn failed_unit_recovers_to_running() {
    let (transitions, _) = observe(Lifecycle::Failed, &serving());
    assert_eq!(transitions, vec![Lifecycle::Running]);
}

#[test]
fn stable_states_produce_no_transitions() {
    assert_eq!(observe(Lifecycle::Asleep, &stopped()).0, Vec::new());
    assert_eq!(observe(Lifecycle::Running, &serving()).0, Vec::new());
    assert_eq!(observe(Lifecycle::Failed, &flapping()).0, Vec::new());
    assert_eq!(observe(Lifecycle::Unconfigured, &stopped()).0, Vec::new());
}

#[test]
fn a_stopped_service_is_not_a_failure() {
    let (transitions, lifecycle) = observe_kind(
        Lifecycle::Running,
        platform_domain::Kind::Service,
        &stopped(),
    );
    assert_eq!(
        transitions,
        vec![Lifecycle::Stopped],
        "a deliberate stop must not be reported as a crash"
    );
    assert_eq!(lifecycle, Lifecycle::Stopped);
}

#[test]
fn an_operator_stop_survives_a_reconcile() {
    let state = state_with("go-hello", Lifecycle::Stopped);
    let spec = [platform_domain::CheckedApp {
        app: platform_domain_from_yaml("go-hello", 8101),
        readiness: platform_domain::Readiness::Ready,
    }];
    assert!(
        state.transitions(&spec).is_empty(),
        "reconciling must not restart a deliberately stopped workload"
    );
}

fn platform_domain_from_yaml(name: &str, port: u16) -> platform_domain::App {
    serde_yaml::from_str(&format!(
        "name: {name}\nprofile: go\nimage: ghcr.io/x/a@sha256:{}\nport: {port}\n",
        "a".repeat(64)
    ))
    .expect("app")
}
