use platformd::snapshot::{self, Snapshot};
use platformd::state::{Lifecycle, State, WorkloadState};
use std::collections::BTreeMap;

fn sample() -> State {
    let mut workloads = BTreeMap::new();
    workloads.insert(
        "go-hello".to_string(),
        WorkloadState {
            lifecycle: Lifecycle::Asleep,
            port: 8101,
            kind: platform_core::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 42,
        },
    );
    workloads.insert(
        "quote\"app".to_string(),
        WorkloadState {
            lifecycle: Lifecycle::Unconfigured,
            port: 8102,
            kind: platform_core::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 7,
        },
    );
    State {
        generation: 3,
        workloads,
        backups: Default::default(),
        stopped_deployments: Default::default(),
    }
}

#[test]
fn exposes_typed_fields() {
    let view = Snapshot::from_state(&sample());
    assert_eq!(view.generation, 3);
    assert_eq!(view.apps.len(), 2);
    let go_hello = view.apps.iter().find(|app| app.name == "go-hello").unwrap();
    assert_eq!(go_hello.lifecycle, "asleep");
    assert_eq!(go_hello.port, 8101);
    assert_eq!(go_hello.since, 42);
}

#[test]
fn serialises_to_valid_json() {
    let parsed: serde_json::Value =
        serde_json::from_str(&Snapshot::from_state(&sample()).to_json()).expect("valid JSON");
    assert_eq!(parsed["generation"], 3);
    assert_eq!(parsed["apps"][0]["name"], "go-hello");
    assert_eq!(parsed["apps"][1]["name"], "quote\"app");
    assert_eq!(parsed["apps"][1]["lifecycle"], "unconfigured");
}

#[test]
fn writes_the_snapshot_with_a_trailing_newline() {
    let dir = std::env::temp_dir().join(format!("platform-snapshot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("status.json");

    snapshot::write(&path, &sample()).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(
        written.ends_with("}\n"),
        "snapshot should end with a newline"
    );
    let parsed: serde_json::Value = serde_json::from_str(&written).expect("valid JSON on disk");
    assert_eq!(parsed["generation"], 3);
    assert!(
        !path.with_extension("tmp").exists(),
        "temp file is renamed away"
    );
}

#[test]
fn overwrites_atomically() {
    let dir = std::env::temp_dir().join(format!("platform-snapshot-rw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("status.json");

    snapshot::write(&path, &sample()).unwrap();
    let mut changed = sample();
    changed.generation = 4;
    snapshot::write(&path, &changed).unwrap();

    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed["generation"], 4);
}

#[test]
fn empty_state_serialises_as_an_empty_list() {
    let view = Snapshot::from_state(&State {
        generation: 0,
        workloads: BTreeMap::new(),
        backups: Default::default(),
        stopped_deployments: Default::default(),
    });
    assert_eq!(view.to_json(), "{\"generation\":0,\"apps\":[]}");
}
