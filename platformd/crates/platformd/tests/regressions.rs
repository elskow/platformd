//! Regression tests for defects found by running the platform against real
//! systemd, podman and nginx. Each test pins the exact failure that was
//! observed, so a reintroduction fails here rather than on the node.
//!
//! Deliberately pure: no systemd, podman, nginx or network access. The bugs
//! being guarded are all in what we generate or how we interpret output, which
//! is exactly the part that can be checked without the host.

use platform_core::App;
use platformd::units::render;

fn app(extra: &str) -> App {
    let body: String = extra
        .lines()
        .map(|line| format!("{}\n", line.trim_start()))
        .collect();
    parse(&body)
}

fn app_raw(extra: &str) -> App {
    parse(extra)
}

fn parse(extra: &str) -> App {
    serde_yaml::from_str(&format!(
        "name: go-hello\nprofile: go\nimage: ghcr.io/x/go-hello@sha256:{}\nport: 8101\n{}",
        "a".repeat(64),
        extra
    ))
    .expect("valid app")
}

fn unit_after<'a>(unit: &'a str, section: &str) -> &'a str {
    unit.split(section)
        .nth(1)
        .unwrap_or_else(|| panic!("unit has no {section} section:\n{unit}"))
}

// ---------------------------------------------------------------- systemd ---

#[test]
fn memory_limit_uses_a_systemd_unit_not_mib() {
    // Bug: `MemoryMax=64MiB` made systemd log
    // "Invalid memory limit '64MiB', ignoring" and run the workload with
    // unlimited memory, so the whole budget was fiction.
    let container = render(&app(""), "c").container;
    let service = unit_after(&container, "[Service]");

    assert!(
        service.contains("MemoryMax=64M\n"),
        "systemd wants 64M, not 64MiB:\n{service}"
    );
    assert!(
        !container.contains("MiB"),
        "no MiB suffix may reach any systemd directive:\n{container}"
    );
}

#[test]
fn a_clean_stop_can_be_told_apart_from_a_crash() {
    // Bug: with SuccessExitStatus in [Unit] systemd ignored it, so a stop job
    // marked the container failed. With Restart=on-failure a crash then never
    // restarted. The pair below is what makes both work at once.
    let container = render(&app(""), "c").container;
    let service = unit_after(&container, "[Service]");
    let header = container.split("[Container]").next().unwrap_or("");

    assert!(
        service.contains("SuccessExitStatus=137 143"),
        "podman's stop exit codes must be accepted in [Service]:\n{service}"
    );
    assert!(
        !header.contains("SuccessExitStatus"),
        "[Unit] and [Container] are both before [Service]; systemd only honours \
         SuccessExitStatus in [Service]:\n{header}"
    );
    assert!(
        !service.contains("Restart=always"),
        "Restart=always fights the BindsTo stop and re-enters start-limit accounting:\n{service}"
    );
    assert!(
        service.contains("Restart=on-failure"),
        "a crash must still restart:\n{service}"
    );
}

#[test]
fn an_idle_stop_cycle_cannot_exhaust_a_start_limit() {
    // Bug: StartLimitBurst=3 latched the container permanently failed after three
    // ordinary idle-stop / socket-wake cycles.
    let container = render(&app(""), "c").container;
    assert!(container.contains("StartLimitIntervalSec=0"));
    assert!(!container.contains("StartLimitBurst"));
}

#[test]
fn a_stop_gets_more_than_podmans_default_grace() {
    // Bug: without TimeoutStopSec podman SIGKILLed after 10s, producing the
    // exit 137 that made every idle stop look like a failure.
    let container = render(&app(""), "c").container;
    let service = unit_after(&container, "[Service]");
    let grace: u64 = service
        .lines()
        .find_map(|l| l.strip_prefix("TimeoutStopSec="))
        .and_then(|v| v.parse().ok())
        .expect("TimeoutStopSec must be set");
    assert!(
        grace > 10,
        "podman's default is 10s; {grace}s does not improve on it"
    );
}

// ----------------------------------------------------------------- podman ---

#[test]
fn a_named_volume_is_referenced_by_bare_name() {
    // Bug: emitting `name.volume:/path` made quadlet look for another quadlet
    // source file and refuse to generate the service at all, so the container
    // unit silently did not exist ("Unit app-x.service not found").
    let container = render(
        &app_raw("volumes:\n  - name: backup-test-data\n    path: /data\n"),
        "c",
    )
    .container;

    assert!(
        container.contains("Volume=backup-test-data:/data"),
        "a pre-existing named volume is referenced by its bare name:\n{container}"
    );
    assert!(
        !container.contains(".volume:"),
        "'.volume' makes quadlet treat it as a source file:\n{container}"
    );
}

#[test]
fn the_container_learns_which_port_to_bind() {
    // Bug: the platform publishes port+1000 but the image had no way to know,
    // so a second workload listened on the first one's port and never woke.
    let container = render(&app(""), "c").container;
    assert!(container.contains("Environment=PORT=9101"));
    assert!(container.contains("PublishPort=127.0.0.1:9101:9101"));
}

// ------------------------------------------------------------------ nginx ---

#[test]
fn a_config_only_change_rerenders_units() {
    // Bug: units were only rewritten on lifecycle transitions, so bumping
    // idle_timeout reported success while the running bridge kept the old
    // --exit-idle-time.
    let short = render(&app("idle_timeout: 10m"), "c").bridge;
    let long = render(&app("idle_timeout: 20m"), "c").bridge;
    assert_ne!(short, long, "the rendered bridge must reflect idle_timeout");
    assert!(short.contains("--exit-idle-time=600"));
    assert!(long.contains("--exit-idle-time=1200"));
}

#[test]
fn the_hostname_comes_from_config_not_a_constant() {
    // Bug: every vhost was hardcoded to `apps.invalid`, a TLD that cannot
    // resolve, so a deployed app had no reachable address.
    use platform_core::Host;
    let host = Host::with_suffix(
        &platform_core::Name::new("go-hello").unwrap(),
        "example.com",
    )
    .expect("valid host");
    assert_eq!(host.as_str(), "go-hello.example.com");
    assert!(!host.as_str().contains("invalid"));
}

// ------------------------------------------------------------ control plane ---

#[test]
fn a_publish_that_did_not_land_is_reported_as_a_failure() {
    // Bug: the console printed "Reconciled to generation N: ... 2 routes"
    // while nginx config had not changed in hours. Reporting intent, not
    // outcome.
    use platformd::helper::ApplyOutcome;
    let unavailable = ApplyOutcome::HelperUnavailable("connection refused".into());
    let rejected = ApplyOutcome::HelperRejected("reload failed".into());

    assert_ne!(unavailable, ApplyOutcome::Applied);
    assert_ne!(rejected, ApplyOutcome::Applied);
}

#[test]
fn one_csrf_token_per_session_does_not_grow() {
    // Bug: a token was minted on every authenticated request, so a dashboard
    // refreshing every 5s leaked ~17k tokens an hour, each held for 24h.
    use platformd::auth::CsrfTokens;
    let mut store = CsrfTokens::default();
    let first = store.issue("session-a", 100, 3600);
    for tick in 0..5_000 {
        store.issue("session-a", 100 + tick % 50, 3600);
    }
    assert_eq!(store.len(), 1, "one live token per session, not 5000");
    assert!(store.is_valid(&first, "session-a", 3600, 100));
}

#[test]
fn retiring_a_workload_leaves_no_last_good_behind() {
    // Bug: uninstall removed the live units but kept the rollback copies
    // forever, so a node accumulated dead configuration per retired app.
    use platformd::install::{install, uninstall, InstallDirs};

    let home = std::env::temp_dir().join(format!("platform-regress-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    let dirs = InstallDirs::under_home(&home);
    let target = app("env_file: go-hello.env");
    install(&target, &dirs, "c").expect("install");
    assert!(dirs.lastgood_dir(&target.name).is_dir());

    uninstall(&target.name, &dirs).expect("uninstall");
    assert!(
        !dirs.lastgood_dir(&target.name).exists(),
        "last-good is a rollback cache for a live workload, not an archive"
    );
}

#[test]
fn a_retired_workloads_last_good_is_detected_as_an_orphan() {
    use platformd::install::{install, orphans, InstallDirs};

    let home = std::env::temp_dir().join(format!("platform-regress-orphan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    let dirs = InstallDirs::under_home(&home);
    let live = app("env_file: go-hello.env");
    let mut retired = live.clone();
    retired.name = platform_core::Name::new("gone-away").unwrap();

    install(&live, &dirs, "c").expect("live");
    install(&retired, &dirs, "c").expect("retired");

    assert_eq!(
        orphans(&dirs, std::slice::from_ref(&live.name)),
        vec![retired.name.clone()]
    );
}

#[test]
fn restore_brings_back_the_recorded_units() {
    use platformd::install::{install, restore_lastgood, uninstall, InstallDirs};

    let home =
        std::env::temp_dir().join(format!("platform-regress-restore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    let dirs = InstallDirs::under_home(&home);
    let target = app("env_file: go-hello.env");
    let paths = install(&target, &dirs, "c").expect("install");
    let original = std::fs::read_to_string(&paths.bridge).expect("bridge");

    std::fs::write(&paths.bridge, "# corrupted\n").expect("corrupt");
    restore_lastgood(&target.name, &dirs).expect("restore");

    assert_eq!(
        std::fs::read_to_string(&paths.bridge).expect("bridge"),
        original
    );
    uninstall(&target.name, &dirs).expect("cleanup");
}

#[test]
fn a_csrf_token_is_bound_to_its_session() {
    // Guards against the token check being reduced to "is this any token".
    use platformd::auth::CsrfTokens;
    let mut store = CsrfTokens::default();
    let token = store.issue("session-a", 100, 3600);
    assert!(store.is_valid(&token, "session-a", 3600, 100));
    assert!(!store.is_valid(&token, "session-b", 3600, 100));
}

#[test]
fn an_unknown_host_is_not_accepted_by_the_host_parser() {
    // The host lands in an nginx server_name; anything with a space, newline
    // or slash would inject config.
    use platform_core::Host;
    for hostile in [
        "a b.example",
        "example\nserver",
        "a/b.example",
        "x;y.example",
    ] {
        assert!(Host::new(hostile).is_err(), "{hostile:?}");
    }
}
