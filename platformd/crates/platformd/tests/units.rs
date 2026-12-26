use platform_domain::App;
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
        "name: go-hello\nprofile: go\nimage: ghcr.io/x/go-hello@sha256:{}\nport: 8101\n{}",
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
fn socket_unit_binds_the_workload_port() {
    let units = render(&parse(""), "abc123");
    let socket = units.socket.as_deref().expect("web has a socket");
    assert!(socket.contains("[Socket]"));
    assert!(socket.contains("ListenStream=127.0.0.1:8101"));
    assert!(socket.contains("Accept=no"));
    assert!(socket.contains("Service=app-go-hello-bridge.service"));
    assert!(socket.starts_with("# rendered by platformd"));
}

#[test]
fn bridge_unit_forwards_to_the_container_port() {
    let units = render(&parse("    idle_timeout: 10m\n"), "abc123");
    let bridge = units.bridge.as_deref().expect("web has a bridge");
    assert!(bridge.contains("Wants=app-go-hello.service"));
    assert!(bridge.contains("--exit-idle-time=600"));
    assert!(bridge.contains("127.0.0.1:9101"));
}

#[test]
fn container_unit_carries_resources_and_restart_policy() {
    let units = render(&parse("    mem: 128MiB\n    cpu: 0.5\n"), "abc123");
    assert!(units
        .container
        .contains("BindsTo=app-go-hello-bridge.service"));
    assert!(
        units.container.contains("StartLimitIntervalSec=0"),
        "idle stop/start cycles must not exhaust a start limit"
    );
    assert!(units.container.contains("Restart=on-failure"));
    assert!(units.container.contains("PublishPort=127.0.0.1:9101:9101"));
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
    assert!(units.container.contains("Restart=on-failure"));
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
        "quadlet treats NAME.volume as a source quadlet file; a pre-existing \
         named volume must be referenced by bare name, got: {}",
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
    let files = units.files(&platform_domain::Name::new("go-hello").unwrap());
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "app-go-hello.socket",
            "app-go-hello-bridge.service",
            "app-go-hello.container"
        ]
    );
}

#[test]
fn installs_and_uninstalls_with_lastgood_copies() {
    use platformd::runtime::install::{install, uninstall, InstallDirs};

    let dir = temp_dir("install");
    let dirs = InstallDirs::under_home(&dir);
    let app = parse("    env_file: go-hello.env\n");

    let paths = install(&app, &dirs, "commit1").expect("install");
    assert!(paths.socket.is_file());
    assert!(paths.bridge.is_file());
    assert!(paths.container.is_file());
    assert_eq!(
        std::fs::read_dir(dirs.lastgood.join("go-hello"))
            .unwrap()
            .count(),
        3
    );

    let removed = uninstall(&app.name, &dirs).expect("uninstall");
    assert_eq!(removed.len(), 6, "three units plus three last-good copies");
    assert!(!paths.socket.exists());
    assert!(
        !dirs.lastgood.join("go-hello").exists(),
        "last-good is a rollback cache for a live workload, not an archive"
    );
    assert_eq!(
        uninstall(&app.name, &dirs).unwrap(),
        Vec::<std::path::PathBuf>::new()
    );
}

#[test]
fn container_port_is_exposed_to_the_workload() {
    let units = render(&parse(""), "abc");
    assert!(
        units.container.contains(r#"Environment="PORT=9101""#),
        "the image must learn which port to bind; got: {}",
        units.container
    );
    assert!(units.container.contains("PublishPort=127.0.0.1:9101:9101"));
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
    assert!(
        !dirs.lastgood_dir(&app.name).exists(),
        "retiring a workload must not leave last-good files behind"
    );
}

#[test]
fn restore_puts_last_good_units_back() {
    use platformd::runtime::install::{install, restore_lastgood, uninstall, InstallDirs};

    let dir = temp_dir("restore");
    let dirs = InstallDirs::under_home(&dir);
    let app = parse("    env_file: go-hello.env\n");

    let paths = install(&app, &dirs, "commit1").expect("install");
    let original = std::fs::read_to_string(&paths.bridge).expect("bridge");

    std::fs::write(&paths.bridge, "# corrupted\n").expect("corrupt");

    let restored = restore_lastgood(&app.name, &dirs).expect("restore");
    assert_eq!(restored.len(), 3);
    assert_eq!(
        std::fs::read_to_string(&paths.bridge).expect("bridge"),
        original,
        "restore must bring back the last-good content"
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
    gone.name = platform_domain::Name::new("retired-app").unwrap();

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
    assert!(
        units
            .container
            .contains("Environment=\"JAVA_OPTS=-Xmx1g -Dfoo=bar\""),
        "a value with spaces must be quoted: {}",
        units.container
    );
}

#[test]
fn quotes_and_backslashes_in_values_are_escaped() {
    let units = render(&parse("    env: { TOKEN: \"a\\\"b\\\\c\" }\n"), "abc123");
    assert!(
        units.container.contains(r#"Environment="TOKEN=a\"b\\c""#),
        "quotes and backslashes must be escaped: {}",
        units.container
    );
}

#[test]
fn newline_values_never_reach_the_unit_file() {
    let units = render(&parse("    env: {CERT: \"line1\\nline2\"}\n"), "abc123");
    assert!(
        !units.container.contains("CERT=line1"),
        "multiline values are skipped, not injected: {}",
        units.container
    );
    assert!(!units.container.contains("line2"));
}

#[test]
fn a_link_becomes_an_ordering_edge_in_the_unit() {
    let units = render(
        &parse("    deployment: shop\n    links: [shop-db]\n"),
        "abc",
    );
    assert!(
        units.container.contains("After=app-shop-db.service"),
        "the dependent starts after its provider: {}",
        units.container
    );
    assert!(
        units.container.contains("Wants=app-shop-db.service"),
        "starting the dependent pulls its provider in: {}",
        units.container
    );
}

#[test]
fn a_linked_service_gets_a_tcp_readiness_gate() {
    let app = parse("    deployment: shop\n    links: [shop-db]\n");
    let ports = BTreeMap::from([("shop-db", 5432)]);
    let units = render_with_links(
        &app,
        "abc",
        platformd::runtime::units::DEFAULT_ENV_DIR,
        &ports,
    );
    let service = units
        .container
        .split("[Service]")
        .nth(1)
        .expect("container unit has a [Service] section");
    assert!(
        service.contains("ExecStartPre=/opt/platform/bin/platformd wait-ready --timeout"),
        "the dependent must wait for its provider via native wait-ready: {service}"
    );
    assert!(service.contains("shop-db:5432"), "{service}");
    assert!(
        !units
            .container
            .split("[Container]")
            .next()
            .unwrap()
            .contains("ExecStartPre"),
        "a service directive cannot live in [Unit]"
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
fn the_socket_and_bridge_are_part_of_the_deployment_transaction() {
    let app = parse("    deployment: shop\n    links: []\n");
    let units = render(&app, "abc");
    let socket = units.socket.expect("a web app has a socket");
    let bridge = units.bridge.expect("a web app has a bridge");
    assert!(
        socket.contains("PartOf=deployment-shop.target"),
        "a target stop must stop the socket in the same transaction: {socket}"
    );
    assert!(
        bridge.contains("PartOf=deployment-shop.target"),
        "a target stop must stop the bridge too: {bridge}"
    );
}

#[test]
fn target_port_remaps_container_port_and_port_env() {
    let units = render(&parse("    target_port: 3000\n"), "abc");
    assert!(units.container.contains("PublishPort=127.0.0.1:9101:3000"));
    assert!(units.container.contains(r#"Environment="PORT=3000""#));
    assert!(units
        .container
        .contains("PodmanArgs=--sysctl=net.ipv4.ip_unprivileged_port_start=0"));
}

#[test]
fn command_renders_exec_directive_with_quoting() {
    let units = render(
        &parse("    command: [redis-server, --appendonly, \"yes please\"]\n"),
        "abc",
    );
    assert!(
        units
            .container
            .contains("Exec=redis-server --appendonly \"yes please\""),
        "{}",
        units.container
    );
}
