use platform_domain::Name;
use platformd::runtime::projects::{Cache, CachedProject, ProjectStatus};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn root(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "platformd-project-cache-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("cache root");
    path
}

fn cached(commit: &str) -> CachedProject {
    CachedProject {
        contract: serde_json::json!({ "version": 1, "apps": {} }),
        pinned_images: BTreeMap::new(),
        apps_yaml: "apps: []\n".to_string(),
        commit: commit.to_string(),
        nar_hash: None,
        evaluated_at: 1_700_000_000,
    }
}

fn name() -> Name {
    Name::new("prospectus").expect("project name")
}

#[test]
fn shared_project_reads_reuse_memory_and_refresh_after_external_rewrites() {
    let root = root("shared");
    let cache = Cache::new(root.clone());
    let name = name();
    cache.write(&name, &cached("commit-one")).expect("write");
    let first = cache.read_shared(&name).expect("first").expect("cached");
    let second = cache.read_shared(&name).expect("second").expect("cached");
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(first.commit, "commit-one");

    let before = cache.keys(std::slice::from_ref(&name));
    std::fs::write(
        root.join("prospectus.json"),
        serde_json::to_vec_pretty(&cached("commit-two-is-longer")).expect("serialize"),
    )
    .expect("external rewrite");
    let third = cache.read_shared(&name).expect("third").expect("cached");
    assert_eq!(third.commit, "commit-two-is-longer");
    assert!(!Arc::ptr_eq(&first, &third));
    assert_ne!(before, cache.keys(&[name]));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn status_cache_tracks_writes_and_external_updates() {
    let root = root("status");
    let cache = Cache::new(root.clone());
    let name = name();
    let initial = ProjectStatus {
        last_attempt: 10,
        last_error: None,
        commit: Some("one".to_string()),
        evaluated_at: Some(10),
    };
    cache.write_status(&name, &initial).expect("write status");
    assert_eq!(cache.status(&name), initial);

    let updated = ProjectStatus {
        last_attempt: 11,
        last_error: Some("boom".to_string()),
        commit: Some("two".to_string()),
        evaluated_at: Some(11),
    };
    cache.write_status(&name, &updated).expect("update status");
    assert_eq!(cache.status(&name), updated);

    let external = ProjectStatus {
        last_attempt: 12,
        last_error: Some("external failure from disk".to_string()),
        commit: None,
        evaluated_at: None,
    };
    std::fs::write(
        root.join("prospectus.status.json"),
        serde_json::to_vec_pretty(&external).expect("serialize"),
    )
    .expect("external status write");
    assert_eq!(cache.status(&name), external);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn removing_a_project_evicts_cached_project_and_status() {
    let root = root("remove");
    let cache = Cache::new(root.clone());
    let name = name();
    cache.write(&name, &cached("commit-one")).expect("write");
    cache
        .write_status(
            &name,
            &ProjectStatus {
                last_attempt: 10,
                last_error: None,
                commit: Some("commit-one".to_string()),
                evaluated_at: Some(10),
            },
        )
        .expect("write status");
    assert!(cache.read_shared(&name).expect("read").is_some());
    assert_ne!(cache.status(&name), ProjectStatus::default());

    cache.remove(&name).expect("remove");
    assert!(cache.read_shared(&name).expect("read missing").is_none());
    assert_eq!(cache.status(&name), ProjectStatus::default());
    let _ = std::fs::remove_dir_all(root);
}
