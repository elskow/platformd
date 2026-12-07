use platform_domain::{App, Name};
use platformd::runtime::config::Retention;
use platformd::runtime::install::{artifacts, install, InstallDirs};
use platformd::runtime::retention::cleanup;
use platformd::runtime::workloads::State;
use std::path::Path;

fn app() -> App {
    serde_yaml::from_str(
        "name: shop-web\nprofile: go\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\nenv_file: shop-web.env\nvolumes:\n  - name: shop-data\n    path: /data\n",
    )
    .expect("app")
}

fn fixture(tag: &str) -> (std::path::PathBuf, InstallDirs) {
    let home =
        std::env::temp_dir().join(format!("platform-retention-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let dirs = InstallDirs::from_config(&home, Path::new("envs"));
    (home, dirs)
}

#[test]
fn install_artifacts_name_env_and_volumes() {
    let (_home, dirs) = fixture("artifacts");
    let app = app();
    install(&app, &dirs, "c0ffee").expect("install");
    std::fs::create_dir_all(dirs.env_dir()).expect("env dir");
    let env = dirs.env_dir().join("shop-web.env");
    std::fs::write(&env, "TOKEN=x").expect("env file");

    let found = artifacts(&dirs, &app.name);
    assert_eq!(found.volumes, vec!["shop-data".to_string()]);
    assert_eq!(found.env_files, vec![env]);
}

#[test]
fn retired_apps_lose_backups_env_and_state() {
    let (home, dirs) = fixture("purge");
    let app = app();
    install(&app, &dirs, "c0ffee").expect("install");
    std::fs::create_dir_all(dirs.env_dir()).expect("env dir");
    let env = dirs.env_dir().join("shop-web.env");
    std::fs::write(&env, "TOKEN=x").expect("env file");
    let backups = home.join("backups");
    std::fs::create_dir_all(backups.join("shop-web")).expect("backup dir");
    std::fs::write(backups.join("shop-web").join("one.tar.gz"), "archive").expect("archive");

    let mut state = State::default();
    state
        .retired
        .insert("shop-web".into(), artifacts(&dirs, &app.name));
    state.backups.insert("shop-web".into(), 1);

    let outcome = cleanup(
        Retention {
            images: false,
            data: true,
        },
        &dirs,
        &backups,
        &[],
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
    );

    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert!(!env.exists());
    assert!(!backups.join("shop-web").exists());
    assert_eq!(state.retired.len(), 0);
    assert_eq!(state.backups.len(), 0);
    assert!(outcome
        .purged
        .iter()
        .any(|line| line.starts_with("shop-web:")));
}

#[test]
fn a_live_name_keeps_its_retired_marker_and_data() {
    let (home, dirs) = fixture("live");
    let app = app();
    let backups = home.join("backups");
    std::fs::create_dir_all(backups.join("shop-web")).expect("backup dir");
    std::fs::write(backups.join("shop-web").join("one.tar.gz"), "archive").expect("archive");

    let mut state = State::default();
    state
        .retired
        .insert("shop-web".into(), artifacts(&dirs, &app.name));
    let live = vec![Name::new("shop-web").unwrap()];

    let outcome = cleanup(
        Retention {
            images: false,
            data: true,
        },
        &dirs,
        &backups,
        &live,
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
    );

    assert_eq!(outcome.errors, Vec::<String>::new());
    assert_eq!(state.retired.len(), 0);
    assert!(
        backups.join("shop-web").join("one.tar.gz").exists(),
        "a re-added app must keep its backup"
    );
}

#[test]
fn orphaned_backups_and_env_files_are_swept_without_a_retired_marker() {
    let (home, dirs) = fixture("orphans");
    std::fs::create_dir_all(dirs.env_dir()).expect("env dir");
    let env = dirs.env_dir().join("ghost.env");
    std::fs::write(&env, "TOKEN=x").expect("env file");
    let backups = home.join("backups");
    std::fs::create_dir_all(backups.join("ghost")).expect("backup dir");
    std::fs::write(backups.join("ghost").join("one.tar.gz"), "archive").expect("archive");

    let mut state = State::default();
    let outcome = cleanup(
        Retention {
            images: false,
            data: true,
        },
        &dirs,
        &backups,
        &[],
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
    );

    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert!(!env.exists());
    assert!(!backups.join("ghost").exists());
}
