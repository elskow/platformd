use platform_domain::{App, Kind, Name, Port};
use platformd::runtime::units::{render, render_with_env, render_with_links, Units};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

fn parse(extra: &str) -> App {
    let body = extra.lines().fold(String::new(), |mut acc, line| {
        let _ = writeln!(acc, "{}", line.trim_start());
        acc
    });
    serde_yaml::from_str(&format!(
        "name: go-hello\nimage: ghcr.io/x/go-hello@sha256:{}\n{}",
        "a".repeat(64),
        body
    ))
    .expect("valid app")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-units-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: units temp dir");
    dir
}

#[test]
fn web_renders_only_a_container_unit() {
    let units = render(&parse("    idle_timeout: 10m\n"), "abc123");
    let files = units.files(&Name::new("go-hello").unwrap());
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, "app-go-hello.container");
    assert!(!units.container.contains("bridge"));
    assert!(!units.container.contains(".socket"));
    assert!(units.container.starts_with("# rendered by platformd"));
}

#[test]
fn container_unit_carries_resources_and_restart_policy() {
    let units = render(&parse("    mem: 128MiB\n    cpu: 0.5\n"), "abc123");
    assert!(!units.container.contains("BindsTo="));
    assert!(
        units.container.contains("StartLimitIntervalSec=0"),
        "idle stop/start cycles must not exhaust a start limit"
    );
    assert!(units.container.contains("Restart=on-failure"));
    assert!(units.container.contains("PublishPort=127.0.0.1:9100:8080"));
    assert!(units.container.contains("NoNewPrivileges=true"));
    assert!(units.container.contains("DropCapability=NET_RAW"));
    assert!(units.container.contains("PidsLimit=256"));
    assert!(
        units.container.contains("MemoryHigh=108M"),
        "soft cgroup cushion must sit at 85% of MemoryMax; got: {}",
        units.container
    );
    assert!(
        units.container.contains("MemoryMax=128M"),
        "systemd rejects MiB suffixes; got: {}",
        units.container
    );
    assert!(
        units.container.contains("MemorySwapMax=64M"),
        "swap cap must sit at 50% of MemoryMax (clamped 32..=256); got: {}",
        units.container
    );
    assert!(
        !units.container.contains("MiB"),
        "no MiB unit may reach a systemd directive"
    );
    assert!(units.container.contains("CPUQuota=50%"));
    assert!(units.container.contains("RestartSec=2"));
}

#[test]
fn container_unit_renders_env_map_and_env_file() {
    let units = render(
        &parse("    env_file: go-hello.env\n    env: { APP_MODE: prod }\n"),
        "abc",
    );
    assert!(units
        .container
        .contains("EnvironmentFile=%h/.config/apps/go-hello.env"));
    assert!(units.container.contains(r#"Environment="APP_MODE=prod""#));
}

#[test]
fn environment_file_follows_the_configured_env_dir() {
    let units = render_with_env(
        &parse("    env_file: go-hello.env\n"),
        "abc",
        "/srv/platformd/envs",
    );
    assert!(units
        .container
        .contains("EnvironmentFile=/srv/platformd/envs/go-hello.env"));
}

#[test]
fn container_unit_omits_env_file_when_unset() {
    let units = render(&parse("    env: { A: b }\n"), "abc");
    assert!(!units.container.contains("EnvironmentFile"));
    assert!(units.container.contains(r#"Environment="A=b""#));
}

#[test]
fn stop_of_a_healthy_container_counts_as_success() {
    let units = render(&parse(""), "abc");
    let service = units
        .container
        .split("[Service]")
        .nth(1)
        .expect("container unit has a [Service] section");
    assert!(
        service.contains("SuccessExitStatus=137 143"),
        "podman exit codes must be accepted in [Service], got: {service}"
    );
    let unit_section = units.container.split("[Container]").next().unwrap();
    assert!(
        !unit_section.contains("SuccessExitStatus"),
        "systemd ignores SuccessExitStatus in [Unit] for quadlet units"
    );
    assert!(service.contains("TimeoutStopSec=20"));
}

#[test]
fn container_unit_renders_volumes() {
    let units = render(
        &parse("    volumes: [{ name: data, path: /var/lib/app }]\n"),
        "abc",
    );
    assert!(
        units.container.contains("Volume=data:/var/lib/app"),
        "got: {}",
        units.container
    );
    assert!(
        !units.container.contains(".volume:"),
        "no .volume suffix may reach a Container= directive"
    );
}

#[test]
fn every_unit_carries_the_commit_header() {
    let units = render(&parse(""), "deadbeef");
    for content in units.contents() {
        assert!(
            content.contains("@ deadbeef"),
            "missing header in: {content}"
        );
    }
}

#[test]
fn unit_file_names_match_the_layout() {
    let units: Units = render(&parse(""), "abc");
    let files = units.files(&Name::new("go-hello").unwrap());
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["app-go-hello.container"]);
}

#[test]
fn installs_and_uninstalls_with_lastgood_copies() {
    use platformd::runtime::install::{install, uninstall, InstallDirs};

    let dir = temp_dir("install");
    let dirs = InstallDirs::under_home(&dir);
    let app = parse("    env_file: go-hello.env\n");

    let paths = install(&app, &dirs, "commit1").expect("install");
    assert!(paths.container.is_file());
    assert_eq!(
        std::fs::read_dir(dirs.lastgood.join("go-hello"))
            .unwrap()
            .count(),
        1
    );

    let removed = uninstall(&app.name, &dirs).expect("uninstall");
    assert_eq!(removed.len(), 2, "one unit plus its last-good copy");
    assert!(!paths.container.exists());
    assert!(!dirs.lastgood.join("go-hello").exists());
    assert_eq!(uninstall(&app.name, &dirs).unwrap(), Vec::<PathBuf>::new());
}

#[test]
fn container_port_defaults_to_8080_and_exposes_port_env() {
    let units = render(&parse(""), "abc");
    assert!(
        units.container.contains(r#"Environment="PORT=8080""#),
        "got: {}",
        units.container
    );
    assert!(units.container.contains("PublishPort=127.0.0.1:9100:8080"));
}

#[test]
fn explicit_web_port_remaps_publish_port_and_port_env() {
    let units = render(&parse("    port: 3000\n"), "abc");
    assert!(units.container.contains("PublishPort=127.0.0.1:9100:3000"));
    assert!(units.container.contains(r#"Environment="PORT=3000""#));
}

#[test]
fn job_omits_publish_port_and_port_env() {
    let mut app = parse("");
    app.kind = Kind::Job;
    app.health = platform_domain::Health::None;
    let units = render_with_links(
        &app,
        "abc",
        platformd::runtime::units::DEFAULT_ENV_DIR,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
    );
    assert!(
        !units.container.contains("PublishPort="),
        "{}",
        units.container
    );
    assert!(
        !units.container.contains(r#"Environment="PORT="#),
        "{}",
        units.container
    );
}

#[test]
fn uninstall_removes_last_good_copies() {
    use platformd::runtime::install::{has_lastgood, install, uninstall, InstallDirs};

    let dir = temp_dir("lastgood-clean");
    let dirs = InstallDirs::under_home(&dir);
    let app = parse("    env_file: go-hello.env\n");

    install(&app, &dirs, "commit1").expect("install");
    assert!(has_lastgood(&dirs, &app.name));

    uninstall(&app.name, &dirs).expect("uninstall");
    assert!(!dirs.lastgood_dir(&app.name).exists());
}

#[test]
fn restore_puts_last_good_units_back() {
    use platformd::runtime::install::{install, restore_lastgood, uninstall, InstallDirs};

    let dir = temp_dir("restore");
    let dirs = InstallDirs::under_home(&dir);
    let app = parse("    env_file: go-hello.env\n");

    let paths = install(&app, &dirs, "commit1").expect("install");
    let original = std::fs::read_to_string(&paths.container).expect("container unit");

    std::fs::write(&paths.container, "# corrupted\n").expect("corrupt");

    let restored = restore_lastgood(&app.name, &dirs).expect("restore");
    assert_eq!(restored.len(), 1);
    assert_eq!(
        std::fs::read_to_string(&paths.container).expect("container unit"),
        original
    );

    uninstall(&app.name, &dirs).expect("uninstall");
}

#[test]
fn orphan_detection_sees_directories_without_a_live_workload() {
    use platformd::runtime::install::{install, orphans, InstallDirs};

    let dir = temp_dir("orphans");
    let dirs = InstallDirs::under_home(&dir);
    let kept = parse("    env_file: go-hello.env\n");
    let mut gone = kept.clone();
    gone.name = Name::new("retired-app").unwrap();

    install(&kept, &dirs, "c").expect("install kept");
    install(&gone, &dirs, "c").expect("install gone");

    let found = orphans(&dirs, std::slice::from_ref(&kept.name));
    assert_eq!(found, vec![gone.name], "only the retired one");
}

#[test]
fn values_with_spaces_are_quoted_so_systemd_keeps_them_whole() {
    let units = render(
        &parse("    env: { JAVA_OPTS: \"-Xmx1g -Dfoo=bar\" }\n"),
        "abc123",
    );
    assert!(units
        .container
        .contains("Environment=\"JAVA_OPTS=-Xmx1g -Dfoo=bar\""));
}

#[test]
fn quotes_and_backslashes_in_values_are_escaped() {
    let units = render(&parse("    env: { TOKEN: \"a\\\"b\\\\c\" }\n"), "abc123");
    assert!(units.container.contains(r#"Environment="TOKEN=a\"b\\c""#));
}

#[test]
fn newline_values_never_reach_the_unit_file() {
    let units = render(&parse("    env: {CERT: \"line1\\nline2\"}\n"), "abc123");
    assert!(!units.container.contains("CERT=line1"));
    assert!(!units.container.contains("line2"));
}

#[test]
fn a_link_becomes_an_ordering_edge_and_emits_host_and_port_env() {
    let mut app = parse("    deployment: shop\n    links: [shop-db]\n");
    let service_ports = BTreeMap::from([("shop-db", 5432)]);
    let link_ports = BTreeMap::from([("shop-db", 5432)]);
    let units = render_with_links(
        &app,
        "abc",
        platformd::runtime::units::DEFAULT_ENV_DIR,
        &service_ports,
        &link_ports,
        Some(Port::new(8101).unwrap()),
    );
    assert!(units.container.contains("After=app-shop-db.service"));
    assert!(units.container.contains("Wants=app-shop-db.service"));
    assert!(units
        .container
        .contains(r#"Environment="SHOP_DB_HOST=shop-db""#));
    assert!(units
        .container
        .contains(r#"Environment="SHOP_DB_PORT=5432""#));
    let service = units
        .container
        .split("[Service]")
        .nth(1)
        .expect("container unit has a [Service] section");
    assert!(service.contains("ExecStartPre=/opt/platform/bin/platformd wait-ready --timeout"));
    assert!(service.contains("shop-db:5432"), "{service}");

    // Component-local alias for Nix projects
    app.link_aliases
        .insert(Name::new("shop-db").unwrap(), "db".to_string());
    let aliased = render_with_links(
        &app,
        "abc",
        platformd::runtime::units::DEFAULT_ENV_DIR,
        &service_ports,
        &link_ports,
        Some(Port::new(8101).unwrap()),
    );
    assert!(
        aliased
            .container
            .contains(r#"Environment="DB_HOST=shop-db""#),
        "{}",
        aliased.container
    );
    assert!(
        aliased.container.contains(r#"Environment="DB_PORT=5432""#),
        "{}",
        aliased.container
    );
}

#[test]
fn a_unit_without_links_has_no_ordering_edge() {
    let units = render(&parse("    deployment: shop\n"), "abc");
    let edges: Vec<&str> = units
        .container
        .lines()
        .filter(|line| {
            (line.starts_with("Wants=app-") || line.starts_with("After=app-"))
                && line.ends_with(".service")
                && *line != "After=app-network-network.service"
        })
        .collect();
    assert!(edges.is_empty(), "an unlinked unit has no edges: {edges:?}");
}

#[test]
fn the_container_is_part_of_the_deployment_transaction() {
    let app = parse("    deployment: shop\n    links: []\n");
    let units = render(&app, "abc");
    assert!(units.container.contains("PartOf=deployment-shop.target"));
}

#[test]
fn command_renders_exec_directive_with_quoting() {
    let units = render(
        &parse("    command: [redis-server, --appendonly, \"yes please\"]\n"),
        "abc",
    );
    assert!(units
        .container
        .contains("Exec=redis-server --appendonly \"yes please\""));
}

#[test]
fn local_image_emits_pull_never_and_remote_digest_does_not() {
    let local_yaml = format!(
        "name: proj-web\nimage: localhost/platformd/proj-web:{}\n",
        "b".repeat(64)
    );
    let local_app: App = serde_yaml::from_str(&local_yaml).expect("local app");
    let local_units = render(&local_app, "abc");
    assert!(local_units.container.contains("Pull=never"));

    let remote_units = render(&parse(""), "abc");
    assert!(!remote_units.container.contains("Pull=never"));
}
