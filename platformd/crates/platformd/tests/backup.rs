use platformd::backup::{due, prune, run, timestamp, BackupPlan};
use platformd::runtime::workloads::State;

fn plan(hour: u8, keep: u32) -> BackupPlan {
    BackupPlan {
        name: "go-hello".into(),
        hour,
        keep,
        volumes: vec!["data".into()],
    }
}

#[test]
fn due_only_in_the_configured_hour() {
    let state = State::default();
    let at_3am = 3 * 3600;
    assert!(due(&plan(3, 7), &state, at_3am));
    assert!(!due(&plan(4, 7), &state, at_3am));
}

#[test]
fn not_due_twice_in_the_same_hour() {
    let mut state = State::default();
    state.backups.insert("go-hello".into(), 3 * 3600 + 60);
    assert!(!due(&plan(3, 7), &state, 3 * 3600 + 120));
    assert!(!due(&plan(3, 7), &state, 4 * 3600), "wrong hour");
}

#[test]
fn due_again_the_next_day() {
    let mut state = State::default();
    state.backups.insert("go-hello".into(), 3 * 3600);
    let next_day = 86_400 + 3 * 3600;
    assert!(due(&plan(3, 7), &state, next_day));
}

#[test]
fn stamp_is_stable_and_sortable() {
    let first = timestamp(86_400 * 3 + 3 * 3600);
    let second = timestamp(86_400 * 4 + 3 * 3600);
    assert!(first < second, "{first} should sort before {second}");
}

#[test]
fn prune_keeps_the_newest() {
    let dir = std::env::temp_dir().join(format!("platform-prune-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for stamp in ["00001-030000", "00002-030000", "00003-030000"] {
        std::fs::write(dir.join(format!("{stamp}.tar.gz")), b"x").unwrap();
    }
    assert_eq!(prune(&dir, 2), 1);
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left.len(), 2);
    assert!(!left.iter().any(|name| name.starts_with("00001")));
}

#[test]
fn missing_volumes_is_reported_not_ignored() {
    let dir = std::env::temp_dir().join(format!("platform-novol-{}", std::process::id()));
    let mut plan = plan(3, 7);
    plan.volumes.clear();
    let outcome = run(&plan, &dir, 3 * 3600, &platformd::adapters::podman::Podman);
    assert!(outcome.error.is_some());
}
