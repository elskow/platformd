use platform_core::{App, CheckedApp, Readiness};
use platform_runtime::workloads::{Lifecycle, State};
use std::path::PathBuf;

fn app(name: &str, port: u16) -> App {
    serde_yaml::from_str(&format!(
        "name: {name}\nprofile: go\nimage: ghcr.io/x/a@sha256:{}\nport: {port}\n",
        "a".repeat(64)
    ))
    .unwrap()
}

fn validated(name: &str, port: u16, ready: bool) -> CheckedApp {
    CheckedApp {
        app: app(name, port),
        readiness: if ready {
            Readiness::Ready
        } else {
            Readiness::MissingEnvFile {
                path: PathBuf::from("/x.env"),
                reason: "missing".into(),
            }
        },
    }
}

#[test]
fn first_tick_promotes_ready_apps() {
    let state = State::default();
    let transitions = state.transitions(&[validated("go-hello", 8101, true)]);
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].from, None);
    assert_eq!(transitions[0].to, Some(Lifecycle::Asleep));
}

#[test]
fn unready_apps_land_in_unconfigured() {
    let state = State::default();
    let transitions = state.transitions(&[validated("go-hello", 8101, false)]);
    assert_eq!(transitions[0].to, Some(Lifecycle::Unconfigured));
}

#[test]
fn steady_state_produces_no_transitions() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, true)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    assert!(state.transitions(&spec).is_empty());
    assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Asleep);
}

#[test]
fn readiness_loss_degrades_to_unconfigured() {
    let mut state = State::default();
    let ready = [validated("go-hello", 8101, true)];
    for t in state.transitions(&ready) {
        state.apply(&t, Some(&ready[0].app), None, 1);
    }
    let lost = [validated("go-hello", 8101, false)];
    let transitions = state.transitions(&lost);
    assert_eq!(transitions[0].to, Some(Lifecycle::Unconfigured));
    assert_eq!(transitions[0].from, Some(Lifecycle::Asleep));
}

#[test]
fn removed_apps_retire_and_drop_from_state() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, true)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    let transitions = state.transitions(&[]);
    assert_eq!(transitions[0].to, None);
    state.apply(&transitions[0], None, None, 2);
    assert!(state.workloads.is_empty());
}

#[test]
fn running_workloads_are_not_disturbed() {
    let mut state = State::default();
    state.apply(
        &platform_runtime::workloads::Transition {
            name: platform_core::Name::new("go-hello").unwrap(),
            from: None,
            to: Some(Lifecycle::Running),
            reason: "test".into(),
        },
        Some(&app("go-hello", 8101)),
        None,
        1,
    );
    assert!(state
        .transitions(&[validated("go-hello", 8101, true)])
        .is_empty());
}

#[test]
fn persistence_roundtrip_and_generation_counter() {
    let dir = std::env::temp_dir().join(format!("platform-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state.json");

    let mut state = State::load(&path).unwrap();
    assert_eq!(state.generation, 0);
    let spec = [validated("go-hello", 8101, true)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 99);
    }
    state.store(&path).unwrap();

    let reloaded = State::load(&path).unwrap();
    assert_eq!(reloaded.generation, 1);
    assert_eq!(reloaded.workloads["go-hello"].port, 8101);
    assert_eq!(reloaded.workloads["go-hello"].since, 99);
    assert_eq!(reloaded.workloads["go-hello"].missing_env_file, None);
}

#[test]
fn unconfigured_state_records_missing_env_file() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, false)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 5);
    }
    assert_eq!(
        state.workloads["go-hello"].missing_env_file.as_deref(),
        Some("go-hello.env")
    );
}

#[test]
fn metadata_changes_are_synced_without_a_transition() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, true)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    assert_eq!(state.workloads["go-hello"].deployment, None);

    let mut grouped = spec[0].app.clone();
    grouped.deployment = Some(platform_core::Name::new("shop").unwrap());
    let grouped_spec = [CheckedApp {
        app: grouped,
        readiness: Readiness::Ready,
    }];
    state.sync_metadata(&grouped_spec);
    assert_eq!(
        state.workloads["go-hello"].deployment.as_deref(),
        Some("shop"),
        "adding a deployment to a running workload must reach the state file"
    );
    assert!(
        state.transitions(&grouped_spec).is_empty(),
        "a metadata change is not a lifecycle transition"
    );

    let ungrouped = spec[0].app.clone();
    let ungrouped_spec = [CheckedApp {
        app: ungrouped,
        readiness: Readiness::Ready,
    }];
    state.sync_metadata(&ungrouped_spec);
    assert_eq!(state.workloads["go-hello"].deployment, None);
}

#[test]
fn corrupt_state_names_are_skipped_not_panicked_on() {
    let mut state = State::default();
    state.workloads.insert(
        "BAD NAME!!".to_string(),
        platform_runtime::workloads::WorkloadState {
            lifecycle: Lifecycle::Running,
            port: 8101,
            kind: platform_core::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 0,
        },
    );
    let transitions = state.transitions(&[]);
    assert!(
        transitions.is_empty(),
        "an unparseable state entry must not produce transitions, let alone panic"
    );
}
