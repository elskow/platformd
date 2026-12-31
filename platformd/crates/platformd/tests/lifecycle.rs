use platform_domain::{CheckedApp, Kind, Name, Readiness, UnitStatus};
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

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "test fixture takes the persisted always_on flag as a bool column"
)]
fn workload_state(
    lifecycle: Lifecycle,
    kind: Kind,
    always_on: bool,
) -> platformd::runtime::workloads::WorkloadState {
    platformd::runtime::workloads::WorkloadState {
        lifecycle,
        port: 8101,
        kind,
        deployment: None,
        always_on,
        missing_env_file: None,
        since: 0,
        last_active: 0,
    }
}

fn state_with(name: &str, lifecycle: Lifecycle) -> State {
    let mut state = State::default();
    state.workloads.insert(
        name.to_string(),
        workload_state(lifecycle, Kind::Web, false),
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
    app_from_yaml(name, port, false)
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "test fixture mirrors the YAML always_on bool"
)]
fn app_from_yaml(name: &str, port: u16, always_on: bool) -> platform_domain::App {
    serde_yaml::from_str(&format!(
        "name: {name}\nimage: ghcr.io/x/a@sha256:{}\nport: {port}\nalways_on: {always_on}\n",
        "a".repeat(64)
    ))
    .expect("app")
}

fn checked(app: platform_domain::App) -> CheckedApp {
    CheckedApp {
        app,
        readiness: Readiness::Ready,
    }
}

#[test]
fn always_on_web_starts_running_and_inactive_running_goes_stopped() {
    let app = checked(app_from_yaml("go-hello", 8101, true));
    let state = State::default();
    let transitions = state.transitions(std::slice::from_ref(&app));
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));

    let mut state = State::default();
    state.workloads.insert(
        "go-hello".into(),
        workload_state(Lifecycle::Running, Kind::Web, true),
    );
    let name = Name::new("go-hello").unwrap();
    let stopped = UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: 0,
    };
    let transitions = state.observe(&name, &stopped, 10);
    assert_eq!(transitions[0].to, Some(Lifecycle::Stopped));

    let mut auto = State::default();
    auto.workloads.insert(
        "go-hello".into(),
        workload_state(Lifecycle::Running, Kind::Web, false),
    );
    let asleep = auto.observe(&name, &stopped, 10);
    assert_eq!(asleep[0].to, Some(Lifecycle::Asleep));
}

#[test]
fn toggling_always_on_updates_metadata_and_readiness_transition() {
    let mut state = state_with("go-hello", Lifecycle::Asleep);
    let enabled = checked(app_from_yaml("go-hello", 8101, true));
    state.sync_metadata(std::slice::from_ref(&enabled));
    assert!(state.workloads["go-hello"].always_on);
    let transitions = state.transitions(std::slice::from_ref(&enabled));
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));
    state.apply(
        &transitions[0],
        Some(&enabled.app),
        Some(&Readiness::Ready),
        20,
    );
    assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Running);
    assert!(state.workloads["go-hello"].always_on);

    let disabled = checked(app_from_yaml("go-hello", 8101, false));
    state.sync_metadata(std::slice::from_ref(&disabled));
    assert!(!state.workloads["go-hello"].always_on);
    assert_eq!(state.transitions(std::slice::from_ref(&disabled)), []);
}

#[test]
fn non_web_workloads_and_old_persisted_state_keep_previous_behavior() {
    let mut service = State::default();
    service.workloads.insert(
        "database".into(),
        workload_state(Lifecycle::Running, Kind::Service, true),
    );
    let name = Name::new("database").unwrap();
    let stopped = UnitStatus {
        active: false,
        activating: false,
        frozen: false,
        restart_count: 0,
    };
    assert_eq!(
        service.observe(&name, &stopped, 5)[0].to,
        Some(Lifecycle::Stopped)
    );
    let mut service_spec = app_from_yaml("database", 5432, false);
    service_spec.kind = Kind::Service;
    let service_app = checked(service_spec);
    let fresh = State::default();
    assert_eq!(
        fresh.transitions(std::slice::from_ref(&service_app))[0].to,
        Some(Lifecycle::Running)
    );
    let mut sleeping = State::default();
    sleeping.workloads.insert(
        "database".into(),
        workload_state(Lifecycle::Asleep, Kind::Service, false),
    );
    assert_eq!(
        sleeping.transitions(std::slice::from_ref(&service_app)),
        [],
        "reconciling must not wake an idle service"
    );

    let legacy: platformd::runtime::workloads::WorkloadState = serde_json::from_str(
        r#"{"lifecycle":"asleep","port":8101,"kind":"web","missing_env_file":null,"since":3,"last_active":2}"#,
    )
    .expect("legacy persisted workload state");
    assert!(!legacy.always_on);
    assert!(legacy.auto_sleeps());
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
