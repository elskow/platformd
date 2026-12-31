#[expect(
    dead_code,
    reason = "shared fixture is only partly exercised by this binary"
)]
mod common;

use common::Recording;
use platform_domain::{Kind, Name, UnitStatus};
use platformd::runtime::activation::Activation;
use platformd::runtime::workloads::{
    count_lifecycles, health::deployment_status, health::is_healthy, health::is_idle,
    observe_recorded, DeploymentState, Lifecycle, LifecycleCounts, State, StateError, StateStore,
    WorkloadState,
};

#[test]
fn a_service_asleep_is_not_healthy() {
    assert!(!is_healthy(Lifecycle::Asleep, &Kind::Service));
}

#[test]
fn a_web_workload_asleep_is_still_healthy() {
    assert!(is_healthy(Lifecycle::Asleep, &Kind::Web));
    assert!(is_healthy(Lifecycle::Running, &Kind::Service));
    assert!(is_healthy(Lifecycle::Frozen, &Kind::Web));
    assert!(!is_healthy(Lifecycle::Stopped, &Kind::Web));
    assert!(!is_healthy(Lifecycle::Failed, &Kind::Web));
}

#[test]
fn only_stopped_and_asleep_are_idle() {
    assert!(is_idle(Lifecycle::Stopped));
    assert!(is_idle(Lifecycle::Asleep));
    assert!(!is_idle(Lifecycle::Running));
    assert!(!is_idle(Lifecycle::Failed));
    assert!(!is_idle(Lifecycle::Waking));
    assert!(!is_idle(Lifecycle::Frozen));
    assert!(!is_idle(Lifecycle::Unconfigured));
}

#[test]
fn counts_partition_the_fleet() {
    let counts = count_lifecycles([
        Lifecycle::Running,
        Lifecycle::Asleep,
        Lifecycle::Frozen,
        Lifecycle::Failed,
        Lifecycle::Unconfigured,
        Lifecycle::Stopped,
        Lifecycle::Waking,
    ]);
    assert_eq!(
        counts,
        LifecycleCounts {
            running: 1,
            asleep: 2,
            failed: 1,
            unconfigured: 1,
            total: 7,
        }
    );
}

fn state_with(lifecycle: Lifecycle) -> State {
    let mut state = State::default();
    state.workloads.insert(
        "go-hello".to_string(),
        WorkloadState {
            lifecycle,
            port: 8101,
            kind: Kind::Web,
            deployment: None,
            always_on: false,
            missing_env_file: None,
            since: 0,
            last_active: 0,
        },
    );
    state
}

#[test]
fn an_inactive_unit_leaves_an_asleep_workload_alone() {
    let node = Recording::new();
    let mut state = state_with(Lifecycle::Asleep);
    let transitions = observe_recorded(&node, &mut state, 10);
    assert!(
        transitions.is_empty(),
        "an uninspectable unit must not move the lifecycle"
    );
    assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Asleep);
}

#[test]
fn inspection_results_flow_into_transitions() {
    use platformd::runtime::activation::ActivationError;

    struct Serving;
    impl Activation for Serving {
        fn daemon_reload(&self) -> Result<(), ActivationError> {
            Ok(())
        }
        fn ensure_network(&self) -> Result<(), ActivationError> {
            Ok(())
        }
        fn start_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn restart_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn stop_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn reset_failed(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn freeze_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn thaw_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn reclaim_unit(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn stop_and_disable(&self, _: &Name) -> Result<(), ActivationError> {
            Ok(())
        }
        fn control_deployment(
            &self,
            _: &str,
            _: platformd::runtime::activation::DeploymentAction,
        ) -> Result<(), ActivationError> {
            Ok(())
        }
        fn inspect(&self, _: &Name) -> Result<UnitStatus, ActivationError> {
            Ok(UnitStatus {
                active: true,
                activating: false,
                frozen: false,
                restart_count: 0,
            })
        }
        fn probe_health(
            &self,
            _: u16,
            _: &str,
            _: std::time::Duration,
        ) -> Result<std::time::Duration, ActivationError> {
            Ok(std::time::Duration::from_millis(1))
        }
    }
    let node = Serving;
    let mut state = state_with(Lifecycle::Asleep);
    let transitions = observe_recorded(&node, &mut state, 10);
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].to, Some(Lifecycle::Running));
}

fn path(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-store-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: the temp dir must be creatable");
    dir.join("state.json")
}

fn workload(lifecycle: Lifecycle) -> WorkloadState {
    WorkloadState {
        kind: Kind::Web,
        deployment: None,
        lifecycle,
        port: 8101,
        always_on: false,
        missing_env_file: None,
        since: 1,
        last_active: 1,
    }
}

#[test]
fn concurrent_updates_do_not_lose_writes() {
    use std::sync::Arc;
    let store = Arc::new(StateStore::new());
    let p = Arc::new(path("concurrent"));
    let mut handles = Vec::new();
    for index in 0..8 {
        let store = Arc::clone(&store);
        let p = Arc::clone(&p);
        handles.push(std::thread::spawn(move || {
            store
                .update(&p, |state| {
                    state
                        .workloads
                        .insert(format!("app-{index}"), workload(Lifecycle::Asleep));
                    Ok::<(), StateError>(())
                })
                .unwrap();
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let count = store.read(&p, |state| state.workloads.len()).unwrap();
    assert_eq!(count, 8, "every concurrent insert must survive");
}

#[test]
fn reads_do_not_block_while_an_update_is_in_flight() {
    use std::sync::{mpsc, Arc};
    let store = Arc::new(StateStore::new());
    let p = Arc::new(path("nonblocking-read"));
    store
        .update(&p, |state| {
            state
                .workloads
                .insert("seed".into(), workload(Lifecycle::Running));
            Ok::<(), StateError>(())
        })
        .unwrap();

    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let store_writer = Arc::clone(&store);
    let p_writer = Arc::clone(&p);
    let writer = std::thread::spawn(move || {
        store_writer
            .update(&p_writer, |state| {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                state
                    .workloads
                    .insert("new".into(), workload(Lifecycle::Asleep));
                Ok::<(), StateError>(())
            })
            .unwrap();
    });

    entered_rx.recv().unwrap();
    let snapshot = store.load(&p).unwrap();
    assert_eq!(snapshot.workloads.len(), 1);
    release_tx.send(()).unwrap();
    writer.join().unwrap();

    let updated = store.load(&p).unwrap();
    assert_eq!(updated.workloads.len(), 2);
}

#[test]
fn a_failed_update_leaves_the_file_alone() {
    let store = StateStore::new();
    let p = path("rollback");
    store
        .update(&p, |state| {
            state
                .workloads
                .insert("go-hello".into(), workload(Lifecycle::Running));
            Ok::<(), StateError>(())
        })
        .unwrap();
    let _: Result<(), StateError> = store.update(&p, |state| {
        state.workloads.clear();
        Err(StateError::Io {
            path: p.clone(),
            source: std::io::Error::other("nope"),
        })
    });
    let count = store.read(&p, |state| state.workloads.len()).unwrap();
    assert_eq!(
        count, 1,
        "a failed update must not persist its partial work"
    );
}

#[test]
fn an_all_asleep_deployment_reads_as_asleep() {
    let status = deployment_status(
        "shop".into(),
        &[
            (Lifecycle::Asleep, Kind::Web),
            (Lifecycle::Asleep, Kind::Service),
        ],
    );
    assert_eq!(status.state, DeploymentState::Asleep);
    assert_eq!(status.healthy, 0, "sleeping services are not serving");
    assert_eq!(status.running, 0);
}

#[test]
fn a_mixed_idle_deployment_reads_as_stopped() {
    let status = deployment_status(
        "shop".into(),
        &[
            (Lifecycle::Asleep, Kind::Web),
            (Lifecycle::Stopped, Kind::Service),
        ],
    );
    assert_eq!(status.state, DeploymentState::Stopped);
}

#[test]
fn a_web_asleep_with_its_service_running_stays_running() {
    let status = deployment_status(
        "shop".into(),
        &[
            (Lifecycle::Asleep, Kind::Web),
            (Lifecycle::Running, Kind::Service),
        ],
    );
    assert_eq!(status.state, DeploymentState::Running);
}

#[test]
fn a_failed_member_makes_the_deployment_partial() {
    let status = deployment_status(
        "shop".into(),
        &[
            (Lifecycle::Asleep, Kind::Web),
            (Lifecycle::Failed, Kind::Service),
        ],
    );
    assert_eq!(status.state, DeploymentState::Partial);
}

#[test]
fn an_all_frozen_deployment_reads_as_frozen() {
    let status = deployment_status(
        "shop".into(),
        &[
            (Lifecycle::Frozen, Kind::Web),
            (Lifecycle::Frozen, Kind::Service),
        ],
    );
    assert_eq!(status.state, DeploymentState::Frozen);
    assert_eq!(status.running, 0);
    assert_eq!(status.healthy, 2);
}
