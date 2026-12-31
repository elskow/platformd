use platform_domain::{App, CheckedApp, Readiness};
use platformd::runtime::workloads::{Lifecycle, State};
use std::path::PathBuf;

fn app(name: &str, port: u16) -> App {
    serde_yaml::from_str(&format!(
        "name: {name}\nimage: ghcr.io/x/a@sha256:{}\nport: {port}\n",
        "a".repeat(64)
    ))
    .expect("fixture: the generated app yaml must parse")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvReady {
    Yes,
    No,
}

fn validated(name: &str, port: u16, env: EnvReady) -> CheckedApp {
    CheckedApp {
        app: app(name, port),
        readiness: if env == EnvReady::Yes {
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
    let transitions = state.transitions(&[validated("go-hello", 8101, EnvReady::Yes)]);
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].from, None);
    assert_eq!(transitions[0].to, Some(Lifecycle::Asleep));
}

#[test]
fn unready_apps_land_in_unconfigured() {
    let state = State::default();
    let transitions = state.transitions(&[validated("go-hello", 8101, EnvReady::No)]);
    assert_eq!(transitions[0].to, Some(Lifecycle::Unconfigured));
}

#[test]
fn steady_state_produces_no_transitions() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, EnvReady::Yes)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    assert_eq!(state.transitions(&spec), Vec::new());
    assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Asleep);
}

#[test]
fn readiness_loss_degrades_to_unconfigured() {
    let mut state = State::default();
    let ready = [validated("go-hello", 8101, EnvReady::Yes)];
    for t in state.transitions(&ready) {
        state.apply(&t, Some(&ready[0].app), None, 1);
    }
    let lost = [validated("go-hello", 8101, EnvReady::No)];
    let transitions = state.transitions(&lost);
    assert_eq!(transitions[0].to, Some(Lifecycle::Unconfigured));
    assert_eq!(transitions[0].from, Some(Lifecycle::Asleep));
}

#[test]
fn removed_apps_retire_and_drop_from_state() {
    let mut state = State::default();
    let spec = [validated("go-hello", 8101, EnvReady::Yes)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    let transitions = state.transitions(&[]);
    assert_eq!(transitions[0].to, None);
    state.apply(&transitions[0], None, None, 2);
    assert_eq!(state.workloads.len(), 0);
}

#[test]
fn running_workloads_are_not_disturbed() {
    let mut state = State::default();
    state.apply(
        &platformd::runtime::workloads::Transition {
            name: platform_domain::Name::new("go-hello").unwrap(),
            from: None,
            to: Some(Lifecycle::Running),
            reason: "test".into(),
        },
        Some(&app("go-hello", 8101)),
        None,
        1,
    );
    assert_eq!(
        state.transitions(&[validated("go-hello", 8101, EnvReady::Yes)]),
        Vec::new()
    );
}

#[test]
fn persistence_roundtrip_and_generation_counter() {
    let dir = std::env::temp_dir().join(format!("platform-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state.json");

    let mut state = State::load(&path).unwrap();
    assert_eq!(state.generation, 0);
    let spec = [validated("go-hello", 8101, EnvReady::Yes)];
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
    let spec = [validated("go-hello", 8101, EnvReady::No)];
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
    let spec = [validated("go-hello", 8101, EnvReady::Yes)];
    for t in state.transitions(&spec) {
        state.apply(&t, Some(&spec[0].app), None, 1);
    }
    assert_eq!(state.workloads["go-hello"].deployment, None);

    let mut grouped = spec[0].app.clone();
    grouped.deployment = Some(platform_domain::Name::new("shop").unwrap());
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
        platformd::runtime::workloads::WorkloadState {
            lifecycle: Lifecycle::Running,
            port: 8101,
            kind: platform_domain::Kind::Web,
            deployment: None,
            always_on: false,
            missing_env_file: None,
            since: 0,
            last_active: 0,
        },
    );
    let transitions = state.transitions(&[]);
    assert!(
        transitions.is_empty(),
        "an unparseable state entry must not produce transitions, let alone panic"
    );
}

#[test]
fn the_store_serves_reads_from_memory_after_the_first_load() {
    use platformd::runtime::workloads::StateStore;

    let dir = std::env::temp_dir().join(format!("platform-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: state dir");
    let path = dir.join("state.json");
    let store = StateStore::new();
    store
        .update(&path, |state| {
            state.generation = 7;
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("fixture: seed state");

    std::fs::remove_file(&path).expect("fixture: drop the file behind the cache");
    let generation = store.read(&path, |state| state.generation).expect("read");
    assert_eq!(generation, 7, "reads come from memory, not the file");
}

#[test]
fn shared_snapshots_reuse_cache_and_refresh_after_updates() {
    use platformd::runtime::workloads::StateStore;

    let dir = std::env::temp_dir().join(format!("platform-store-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: state dir");
    let path = dir.join("state.json");
    let store = StateStore::new();
    store
        .update(&path, |state| {
            state.generation = 1;
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("seed");
    let first = store.load_shared(&path).expect("first shared read");
    let second = store.load_shared(&path).expect("second shared read");
    assert!(
        std::sync::Arc::ptr_eq(&first, &second),
        "cached reads share one snapshot"
    );
    store
        .update(&path, |state| {
            state.generation = 2;
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("update");
    let third = store.load_shared(&path).expect("updated shared read");
    assert_eq!(third.generation, 2);
    assert_eq!(
        first.generation, 1,
        "existing readers keep their immutable snapshot"
    );
    assert!(!std::sync::Arc::ptr_eq(&first, &third));
}

#[test]
fn a_write_through_reaches_the_file() {
    use platformd::runtime::workloads::StateStore;

    let dir = std::env::temp_dir().join(format!("platform-store-wt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: state dir");
    let path = dir.join("state.json");
    let store = StateStore::new();
    store
        .update(&path, |state| {
            state.generation = 3;
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("write");

    let reloaded = StateStore::new().load(&path).expect("reload");
    assert_eq!(
        reloaded.generation, 3,
        "the write is on disk, not only in cache"
    );
}
