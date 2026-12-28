use platform_domain::{Name, UnitStatus};
use platformd::runtime::workloads::{Lifecycle, State};

fn serving() -> UnitStatus {
    UnitStatus {
        active: true,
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
            last_active: 0,
        },
    );
    state
}

#[test]
fn a_frozen_unit_moves_the_workload_to_frozen() {
    let mut state = state_with("go-hello", Lifecycle::Running);
    let name = Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &frozen(), 10);
    assert_eq!(transitions[0].to, Some(Lifecycle::Frozen));
    assert!(
        transitions[0].reason.contains("frozen"),
        "reason was {:?}",
        transitions[0].reason
    );
}

#[test]
fn observe_records_the_target_on_the_workload() {
    let mut state = state_with("go-hello", Lifecycle::Asleep);
    let name = Name::new("go-hello").unwrap();
    let transitions = state.observe(&name, &serving(), 42);
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));
    let workload = &state.workloads["go-hello"];
    assert_eq!(workload.lifecycle, Lifecycle::Running);
    assert_eq!(workload.since, 42);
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

#[test]
fn frozen_state_thaws_back_to_running_and_waking_starts_from_asleep() {
    let mut state = state_with("go-hello", Lifecycle::Running);
    let name = Name::new("go-hello").unwrap();
    let frozen = state.mark_frozen(&name, 20).expect("freeze transition");
    assert_eq!(frozen.to, Some(Lifecycle::Frozen));
    let thawed = state.thaw(&name, 30).expect("thaw transition");
    assert_eq!(thawed.from, Some(Lifecycle::Frozen));
    assert_eq!(thawed.to, Some(Lifecycle::Running));
    assert_eq!(state.workloads["go-hello"].last_active, 30);

    let mut state = state_with("go-hello", Lifecycle::Asleep);
    let waking = state.mark_waking(&name, 40).expect("wake transition");
    assert_eq!(waking.to, Some(Lifecycle::Waking));
    assert_eq!(state.workloads["go-hello"].last_active, 40);
}
