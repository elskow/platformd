use platform_domain::{App, Name};
use platformd::runtime::install::{
    install, install_deployment, install_with_links, is_current, sweep_orphaned_lastgood,
    sync_deployments, unmanaged_units, InstallDirs,
};
use std::collections::BTreeMap;

fn dirs(tag: &str) -> InstallDirs {
    let home = std::env::temp_dir().join(format!("platform-install-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    InstallDirs::under_home(&home)
}

fn app() -> App {
    serde_yaml::from_str(
        "name: shop-web\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\n",
    )
    .expect("app")
}

fn app_with_env_file() -> App {
    serde_yaml::from_str(
        "name: shop-web\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\nenv_file: shop-web.env\n",
    )
    .expect("app")
}

#[test]
fn configured_env_root_reaches_installed_units() {
    let home =
        std::env::temp_dir().join(format!("platform-install-env-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let app = app_with_env_file();
    for (root, expected) in [
        ("envs", "%h/envs/shop-web.env"),
        ("/srv/platformd/envs", "/srv/platformd/envs/shop-web.env"),
    ] {
        let dirs = InstallDirs::from_config(&home, std::path::Path::new(root));
        install(&app, &dirs, "c0ffee").expect("install");
        let unit = std::fs::read_to_string(dirs.paths_for(&app.name).container)
            .expect("installed container unit");
        assert!(
            unit.contains(&format!("EnvironmentFile={expected}")),
            "{root}: {unit}"
        );
    }
}

#[test]
fn linked_install_writes_the_provider_readiness_gate() {
    let dirs = dirs("linked-gate");
    let app: App = serde_yaml::from_str(
        "name: shop-web\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\nlinks: [shop-db]\n",
    )
    .expect("app");
    let ports = BTreeMap::from([("shop-db", 5432)]);
    let paths = install_with_links(
        &app,
        &dirs,
        "c0ffee",
        &ports,
        &ports,
        Some(platform_domain::Port::new(8100).unwrap()),
    )
    .expect("install");
    let unit = std::fs::read_to_string(paths.container).expect("container unit");
    assert!(
        unit.contains(
            "ExecStartPre=/opt/platform/bin/platformd wait-ready --timeout 15 shop-db:5432"
        ),
        "{unit}"
    );
}

#[test]
fn current_means_every_rendered_file_matches() {
    let dirs = dirs("current");
    let app = app();
    let rendered = platformd::runtime::units::render(&app, "c0ffee");
    let paths = dirs.paths_for(&app.name);
    assert!(!is_current(&rendered, &paths), "nothing installed yet");
    install(&app, &dirs, "c0ffee").expect("install");
    assert!(is_current(&rendered, &paths));
    std::fs::write(&paths.container, "drifted").unwrap();
    assert!(!is_current(&rendered, &paths), "drift must be detected");
}

#[test]
fn sync_installs_live_targets_and_sweeps_dead_ones() {
    let dirs = dirs("sync");
    let app = app();
    install_deployment(&dirs, "c0ffee", "dead", &[&app]).expect("dead target");
    let live = [(String::from("shop"), vec![&app])]
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let (errors, swept, _) = sync_deployments(&dirs, "c0ffee", &BTreeMap::default(), &live);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(swept, vec!["deployment-dead.target".to_string()]);
    assert!(dirs.deployment_target_path("shop").is_file());
    assert!(!dirs.deployment_target_path("dead").exists());
    assert!(dirs.network_unit_path().is_file());
}

#[test]
fn sweep_removes_only_orphaned_lastgood() {
    let dirs = dirs("sweep");
    let live = Name::new("shop-web").unwrap();
    let dead = Name::new("retired").unwrap();
    for name in [&live, &dead] {
        let dir = dirs.lastgood_dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app-x.container"), "unit").unwrap();
    }
    let swept = sweep_orphaned_lastgood(&dirs, std::slice::from_ref(&live));
    assert_eq!(swept.len(), 1);
    assert!(swept[0].starts_with("retired "), "{swept:?}");
    assert!(dirs.lastgood_dir(&live).is_dir());
    assert!(!dirs.lastgood_dir(&dead).join("app-x.container").exists());
}

#[test]
fn unmanaged_units_lists_installed_but_undeclared_names() {
    let dirs = dirs("unmanaged");
    std::fs::create_dir_all(&dirs.user_units).unwrap();
    std::fs::create_dir_all(&dirs.containers).unwrap();
    std::fs::write(dirs.user_units.join("app-ghost.service"), "unit").unwrap();
    std::fs::write(dirs.user_units.join("app-ghost-bridge.service"), "unit").unwrap();
    std::fs::write(dirs.containers.join("app-ghost.container"), "unit").unwrap();
    std::fs::write(dirs.user_units.join("app-shop-web.socket"), "unit").unwrap();
    std::fs::write(dirs.containers.join("app-network.network"), "unit").unwrap();
    let live = Name::new("shop-web").unwrap();
    assert_eq!(
        unmanaged_units(&dirs, std::slice::from_ref(&live)),
        vec!["ghost".to_string()]
    );
}

#[test]
fn installing_removes_legacy_socket_and_bridge_units() {
    let dirs = dirs("legacy-cleanup");
    let app = app();
    std::fs::create_dir_all(&dirs.user_units).unwrap();
    let socket = dirs.legacy_socket_path(&app.name);
    let bridge = dirs.legacy_bridge_path(&app.name);
    std::fs::write(&socket, "legacy socket").unwrap();
    std::fs::write(&bridge, "legacy bridge").unwrap();
    let lastgood = dirs.lastgood_dir(&app.name);
    std::fs::create_dir_all(&lastgood).unwrap();
    std::fs::write(lastgood.join("app-shop-web.socket"), "legacy").unwrap();
    install(&app, &dirs, "c0ffee").expect("install");
    assert!(!socket.exists(), "legacy socket must be removed");
    assert!(!bridge.exists(), "legacy bridge must be removed");
    assert!(!lastgood.join("app-shop-web.socket").exists());
    assert!(dirs.paths_for(&app.name).container.is_file());
}
