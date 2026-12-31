use platform_domain::Name;
use platformd::runtime::projects::{BuildEvent, BuildKey, BuildState, BuildStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn root(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "platformd-build-store-{tag}-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    path
}

#[test]
fn streams_live_events_and_replays_from_disk() {
    let dir = root("stream");
    let store = Arc::new(BuildStore::new(dir.clone(), 4096));
    let key = BuildKey::Project(Name::new("prospectus").expect("name"));

    let (id, sink) = store
        .start(&key, Some("0123456789abcdef0123456789abcdef01234567"), 100)
        .expect("start");
    let sub = store.subscribe(&key, &id).expect("live sub");
    let mut rx = sub.live.expect("live receiver");
    assert_eq!(sub.record.state, BuildState::Building);

    sink.line("step 1");
    sink.line("step 2");
    let ev1 = rx.try_recv().expect("ev1");
    let ev2 = rx.try_recv().expect("ev2");
    assert_eq!(
        ev1,
        BuildEvent::Line {
            seq: 0,
            line: "step 1".to_string()
        }
    );
    assert_eq!(
        ev2,
        BuildEvent::Line {
            seq: 1,
            line: "step 2".to_string()
        }
    );

    let done = store
        .finish(&key, &id, BuildState::Succeeded, None, 105)
        .expect("finish");
    assert_eq!(done.state, BuildState::Succeeded);
    assert_eq!(rx.try_recv().expect("done"), BuildEvent::Done(done.clone()));

    let replay_mem = store.subscribe(&key, &id).expect("mem replay");
    assert!(replay_mem.live.is_none());
    assert_eq!(replay_mem.lines.len(), 2);

    let reloaded = BuildStore::new(dir.clone(), 4096);
    let replay_disk = reloaded.subscribe(&key, &id).expect("disk replay");
    assert!(replay_disk.live.is_none());
    assert_eq!(replay_disk.record, done);
    assert_eq!(replay_disk.lines[0].1, "step 1");
    assert_eq!(replay_disk.lines[1].1, "step 2");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ring_cap_truncates_lines_and_drops_oldest() {
    let dir = root("cap");
    let store = Arc::new(BuildStore::new(dir.clone(), 4096));
    let key = BuildKey::Project(Name::new("prospectus").expect("name"));
    let (id, sink) = store
        .start(&key, Some("abcdef1234567890"), 10)
        .expect("start");
    sink.line("x".repeat(5000));
    sink.line("y".repeat(2000));
    sink.line("final-line");
    store
        .finish(&key, &id, BuildState::Failed, Some("boom"), 20)
        .expect("finish");

    let sub = store.subscribe(&key, &id).expect("sub");
    assert!(sub.lines.iter().all(|(_, line)| line.len() <= 4096));
    assert_eq!(
        sub.lines.last().map(|(_, s)| s.as_str()),
        Some("final-line")
    );
    assert_eq!(sub.lines.len(), 2, "oldest 4096-byte line must be dropped");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn recover_marks_building_failed_and_sweeps_stale_gcroots() {
    let dir = root("recover");
    let store = Arc::new(BuildStore::new(dir.clone(), 4096));
    let key = BuildKey::Project(Name::new("prospectus").expect("name"));
    let (id, sink) = store.start(&key, Some("1111111"), 50).expect("start");
    sink.line("halfway");

    std::fs::create_dir_all(store.gcroots_dir()).expect("gcroots");
    let stale_root = store.gcroots_dir().join("stale-link");
    std::fs::write(&stale_root, b"stale").expect("stale root");

    let restarted = BuildStore::new(dir.clone(), 4096);
    restarted.recover(99);
    let record = restarted.record(&key);
    assert_eq!(record.id, id);
    assert_eq!(record.state, BuildState::Failed);
    assert_eq!(record.finished_at, 99);
    assert_eq!(
        record.error.as_deref(),
        Some("build interrupted by daemon restart")
    );
    assert!(!stale_root.exists(), "stale gc root must be swept");

    let before = restarted.keys_for(&[Name::new("prospectus").expect("name")]);
    restarted.remove(&key);
    let after = restarted.keys_for(&[Name::new("prospectus").expect("name")]);
    assert_ne!(before, after);
    assert_eq!(restarted.record(&key).state, BuildState::Idle);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn abort_and_remove_notifies_and_writes_no_zombie_files() {
    let dir = root("abort");
    let store = Arc::new(BuildStore::new(dir.clone(), 4096));
    let key = BuildKey::Project(Name::new("prospectus").expect("name"));
    let (id, _sink) = store.start(&key, Some("2222222"), 50).expect("start");
    let mut rx = store.subscribe(&key, &id).expect("sub").live.expect("live");

    store.abort_and_remove(&key, &id);
    assert!(matches!(
        rx.try_recv(),
        Ok(BuildEvent::Done(record)) if record.state == BuildState::Failed
    ));
    assert!(store.subscribe(&key, &id).is_none());
    assert!(!dir.join("projects/prospectus.json").exists());
    assert!(!dir.join("projects/prospectus.log").exists());
    let _ = std::fs::remove_dir_all(dir);
}
