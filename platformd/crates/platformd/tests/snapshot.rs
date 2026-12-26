use platformd::runtime::snapshot;
use platformd::runtime::workloads::{Lifecycle, State, WorkloadState};
use std::collections::{BTreeMap, BTreeSet};

fn sample() -> State {
    let mut workloads = BTreeMap::new();
    workloads.insert(
        "go-hello".to_string(),
        WorkloadState {
            lifecycle: Lifecycle::Asleep,
            port: 8101,
            kind: platform_domain::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 42,
            last_active: 42,
            last_bridge_cpu_usec: 0,
        },
    );
    workloads.insert(
        "quote\"app".to_string(),
        WorkloadState {
            lifecycle: Lifecycle::Unconfigured,
            port: 8102,
            kind: platform_domain::Kind::Web,
            deployment: None,
            missing_env_file: None,
            since: 7,
            last_active: 7,
            last_bridge_cpu_usec: 0,
        },
    );
    State {
        generation: 3,
        workloads,
        backups: BTreeMap::default(),
        stopped_deployments: BTreeSet::default(),
        retired: BTreeMap::default(),
    }
}

#[test]
fn exposes_typed_fields() {
    let view = sample().snapshot();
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
        serde_json::from_str(&sample().snapshot().to_json()).expect("valid JSON");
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

    snapshot::write(&path, &sample().snapshot()).unwrap();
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

    snapshot::write(&path, &sample().snapshot()).unwrap();
    let mut changed = sample();
    changed.generation = 4;
    snapshot::write(&path, &changed.snapshot()).unwrap();

    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed["generation"], 4);
}

#[test]
fn empty_state_serialises_as_an_empty_list() {
    let view = State {
        generation: 0,
        workloads: BTreeMap::new(),
        backups: BTreeMap::default(),
        stopped_deployments: BTreeSet::default(),
        retired: BTreeMap::default(),
    };
    assert_eq!(view.snapshot().to_json(), "{\"generation\":0,\"apps\":[]}");
}
