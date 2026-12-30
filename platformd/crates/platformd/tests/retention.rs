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
            ..Retention::default()
        },
        &dirs,
        &backups,
        &[],
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
        None,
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
            ..Retention::default()
        },
        &dirs,
        &backups,
        &live,
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
        None,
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
            ..Retention::default()
        },
        &dirs,
        &backups,
        &[],
        &mut state,
        platformd::runtime::retention::Runtime::FilesOnly,
        None,
    );

    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert!(!env.exists());
    assert!(!backups.join("ghost").exists());
}

#[cfg(unix)]
#[test]
fn managed_retention_keeps_published_project_images_and_prunes_unreferenced_local_images() {
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    const HEX_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HEX_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    let (home, dirs) = fixture("managed-projects");
    std::fs::create_dir_all(&home).expect("home");
    let rmi_log = home.join("rmi.log");
    let fake_podman = home.join("fake-podman.sh");
    let keep_ref = format!("localhost/platformd/prospectus-web:{HEX_A}");
    let script = format!(
        "#!/bin/sh\n\
case \"$1 $2\" in\n\
  \"ps -a\") exit 0 ;;\n\
  \"image inspect\")\n\
    for arg in \"$@\"; do\n\
      if [ \"$arg\" = \"{keep_ref}\" ]; then\n\
        echo keepid\n\
      fi\n\
    done\n\
    exit 0 ;;\n\
  \"images --format\")\n\
    echo \"keepid|{HEX_A}|localhost/platformd/prospectus-web\"\n\
    echo \"orphanid|{HEX_B}|localhost/platformd/p9-dead00-web\"\n\
    echo \"ext|3|docker.io/library/alpine\"\n\
    exit 0 ;;\n\
esac\n\
if [ \"$1\" = \"rmi\" ]; then\n\
  shift\n\
  printf '%s\\n' \"$@\" >> \"{}\"\n\
  exit 0\n\
fi\n\
exit 1\n",
        rmi_log.display()
    );
    std::fs::write(&fake_podman, script).expect("write fake podman");
    let mut perms = std::fs::metadata(&fake_podman).expect("stat").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&fake_podman, perms).expect("chmod");

    let config = platformd::runtime::config::Config::parse(&format!(
        "manage_systemd = false\n[projects]\npodman_bin = \"{}\"\n",
        fake_podman.display()
    ))
    .expect("config");
    let runtime_dirs = platformd::runtime::Dirs::new(&home, &config.paths);
    let cache = platformd::runtime::projects::Cache::new(home.join(".local/state/platformd/projects"));
    let project = Name::new("prospectus").expect("name");
    cache
        .write(
            &project,
            &platformd::runtime::projects::CachedProject {
                contract: serde_json::json!({ "version": 1, "apps": {} }),
                pinned_images: BTreeMap::from([("web".to_string(), keep_ref)]),
                apps_yaml: format!(
                    "apps:\n- name: prospectus-web\n  profile: go\n  image: localhost/platformd/prospectus-web:{HEX_A}\n  port: 8100\n  deployment: prospectus\n"
                ),
                commit: "0123456789abcdef0123456789abcdef01234567".to_string(),
                nar_hash: None,
                evaluated_at: 1,
            },
        )
        .expect("cache write");

    let projects = platformd::runtime::projects::Projects::start(
        &config,
        &runtime_dirs,
        Arc::new(AtomicBool::new(false)),
    );
    let backups = home.join("backups");
    let mut state = State::default();
    let outcome = cleanup(
        Retention {
            images: true,
            data: false,
            ..Retention::default()
        },
        &dirs,
        &backups,
        &[],
        &mut state,
        platformd::runtime::retention::Runtime::Managed,
        Some(&projects),
    );

    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(outcome.images_removed, 1);
    let removed = std::fs::read_to_string(&rmi_log).expect("rmi log");
    assert!(removed.lines().any(|line| line == "orphanid"), "{removed}");
    assert!(!removed.lines().any(|line| line == "keepid"), "{removed}");
    assert!(!removed.lines().any(|line| line == "ext"), "{removed}");
}
