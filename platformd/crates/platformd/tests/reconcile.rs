use platform_domain::Name;
use platformd::reconcile::Reconcile;
use platformd::runtime::config::Config;
use platformd::runtime::workloads::{Lifecycle, State};
use std::fmt::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Fixture {
    home: PathBuf,
    config_path: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let base = if cfg!(target_os = "macos") {
            PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        };
        let home = base.join(format!("platform-e2e-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("envs")).expect("fixture: envs dir");
        std::fs::create_dir_all(home.join("nginx")).expect("fixture: nginx dir");
        let config_path = home.join("config.toml");
        std::fs::write(
            &config_path,
            format!(
                "manage_systemd = false\n\
                 [spec]\npath = \"apps.yaml\"\n\
                 [dns]\nsuffix = \"example.com\"\n\
                 [paths]\nports_tbl = \"ports.tbl\"\nenv_files = \"envs\"\n\
                 state = \"state.json\"\nsnapshot = \"status.json\"\n\
                 helper_socket = \"{}/helper.sock\"\n",
                home.display()
            ),
        )
        .expect("fixture: config.toml");
        Fixture { home, config_path }
    }

    fn config(&self) -> Config {
        Config::load(&self.config_path).expect("fixture: config loads")
    }

    fn tick(&self) -> platformd::reconcile::report::Report {
        Reconcile::new(self.config(), self.home.clone())
            .tick()
            .expect("tick")
    }

    fn dry_tick(&self) -> platformd::reconcile::report::Report {
        Reconcile::dry_run(self.config(), self.home.clone())
            .tick()
            .expect("dry tick")
    }

    fn write_apps(&self, body: &str) {
        std::fs::write(self.home.join("apps.yaml"), body).expect("fixture: write apps.yaml");
    }

    fn write_env(&self, name: &str, mode: u32) {
        let path = self.home.join("envs").join(format!("{name}.env"));
        std::fs::write(&path, "K=v").expect("fixture: write env file");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
            .expect("fixture: chmod env file");
    }

    fn state(&self) -> State {
        State::load(&self.home.join("state.json")).expect("fixture: state loads")
    }

    fn ports(&self) -> String {
        std::fs::read_to_string(self.home.join("ports.tbl")).unwrap_or_default()
    }

    fn snapshot(&self) -> String {
        std::fs::read_to_string(self.home.join("status.json")).unwrap_or_default()
    }

    fn unit_files(&self) -> Vec<String> {
        let mut found = Vec::new();
        for dir in [
            self.home.join(".config/systemd/user"),
            self.home.join(".config/containers/systemd"),
        ] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    found.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
        }
        found.sort();
        found
    }
}

fn single_app(name: &str, port: u16, env_file: &str) -> String {
    format!(
        "apps:\n  - name: {name}\n    image: ghcr.io/x/{name}@sha256:{DIGEST}\n    port: {port}\n    env_file: {env_file}\n"
    )
}

fn with_routes(body: &str, names: &[&str]) -> String {
    let mut out = body.to_string();
    out.push_str("routes:\n");
    for name in names {
        let _ = writeln!(out, "  - name: {name}");
    }
    out
}

#[test]
fn full_lifecycle_through_reconcile_ticks() {
    let fixture = Fixture::new("lifecycle");
    fixture.write_apps(&with_routes(
        &single_app("go-hello", 8101, "go-hello.env"),
        &["go-hello"],
    ));
    fixture.write_env("go-hello", 0o600);

    let first = fixture.tick();
    assert_eq!(first.apps_seen, 1);
    assert_eq!(first.configured, 1);
    assert_eq!(first.routes, 1);
    assert_eq!(first.generation, 1);
    assert_eq!(fixture.ports(), "go-hello 8100\n");
    assert_eq!(fixture.unit_files().len(), 1);
    assert_eq!(
        fixture.state().workloads["go-hello"].lifecycle,
        Lifecycle::Asleep
    );
    assert!(fixture.snapshot().contains("\"name\":\"go-hello\""));

    let second = fixture.tick();
    assert!(second.transitions.is_empty(), "steady state is idempotent");
    assert_eq!(second.generation, 1);
}

#[test]
fn readiness_gates_routes_and_units_are_still_installed() {
    let fixture = Fixture::new("readiness");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));

    let report = fixture.tick();
    assert_eq!(report.unconfigured, vec![Name::new("go-hello").unwrap()]);
    assert_eq!(report.routes, 0, "unconfigured workloads get no route");
    assert_eq!(
        fixture.state().workloads["go-hello"].lifecycle,
        Lifecycle::Unconfigured
    );

    fixture.write_env("go-hello", 0o600);
    fixture.write_apps(&with_routes(
        &single_app("go-hello", 8101, "go-hello.env"),
        &["go-hello"],
    ));
    let promoted = fixture.tick();
    assert_eq!(promoted.unconfigured, Vec::<Name>::new());
    assert_eq!(promoted.routes, 1);
    assert_eq!(
        fixture.state().workloads["go-hello"].lifecycle,
        Lifecycle::Asleep
    );
}

#[test]
fn a_config_only_commit_rerenders_the_units() {
    let fixture = Fixture::new("drift");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();

    let container_path = fixture
        .home
        .join(".config/containers/systemd/app-go-hello.container");
    let before = std::fs::read_to_string(&container_path).expect("container unit");
    assert!(before.contains(r#"Environment="PORT=8101""#), "{before}");

    fixture.write_apps(&format!(
        "apps:\n  - name: go-hello\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8101\n    env_file: go-hello.env\n    env: {{ APP_MODE: prod }}\n"
    ));
    let report = fixture.tick();
    assert!(
        report.transitions.is_empty(),
        "no lifecycle change expected"
    );
    assert_eq!(report.reinstalled, vec![Name::new("go-hello").unwrap()]);

    let after = std::fs::read_to_string(&container_path).expect("container unit");
    assert!(
        after.contains(r#"Environment="APP_MODE=prod""#),
        "units must be re-rendered when the spec changes: {after}"
    );
}

#[test]
fn legacy_socket_and_bridge_files_are_removed_on_reconcile() {
    let fixture = Fixture::new("legacy");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();
    let user = fixture.home.join(".config/systemd/user");
    std::fs::create_dir_all(&user).unwrap();
    let socket = user.join("app-go-hello.socket");
    let bridge = user.join("app-go-hello-bridge.service");
    std::fs::write(&socket, "legacy").unwrap();
    std::fs::write(&bridge, "legacy").unwrap();
    let report = fixture.tick();
    assert_eq!(report.reinstalled, vec![Name::new("go-hello").unwrap()]);
    assert!(!socket.exists());
    assert!(!bridge.exists());
}

#[test]
fn an_unchanged_spec_does_not_reinstall() {
    let fixture = Fixture::new("stable");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();

    let second = fixture.tick();
    assert!(second.reinstalled.is_empty(), "no drift, no rewrite");
}

#[test]
fn dry_run_changes_nothing_on_disk() {
    let fixture = Fixture::new("dry");
    fixture.write_apps(&with_routes(
        &single_app("go-hello", 8101, "go-hello.env"),
        &["go-hello"],
    ));
    fixture.write_env("go-hello", 0o600);

    let report = fixture.dry_tick();
    assert_eq!(report.routes, 1);
    assert_eq!(report.generation, 0);
    assert_eq!(fixture.ports(), "");
    assert_eq!(fixture.unit_files(), Vec::<String>::new());
    assert!(!fixture.home.join("state.json").exists());
    assert_eq!(fixture.snapshot(), "");
}

#[test]
fn assigned_proxy_port_stays_stable_when_container_port_changes() {
    let fixture = Fixture::new("ports");
    fixture.write_apps(&single_app("go-hello", 8080, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();

    fixture.write_apps(&single_app("go-hello", 3000, "go-hello.env"));
    let report = Reconcile::new(fixture.config(), fixture.home.clone())
        .tick()
        .expect("container port change keeps internal proxy slot");
    assert_eq!(report.apps_seen, 1);
    assert_eq!(fixture.ports(), "go-hello 8100\n");
}

#[test]
fn removal_retires_and_uninstalls() {
    let fixture = Fixture::new("retire");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();

    fixture.write_apps("apps: []\n");
    let report = fixture.tick();
    assert!(
        report.uninstalled.len() >= 2,
        "units and their last-good copies must both go: {:?}",
        report.uninstalled
    );
    assert_eq!(fixture.unit_files(), Vec::<String>::new());
    let lastgood = fixture
        .home
        .join(".local/state/platformd/lastgood/go-hello");
    assert!(
        !lastgood.exists(),
        "a retired workload must not leave a last-good directory behind"
    );
    assert_eq!(fixture.state().workloads.len(), 0);
    assert!(fixture.snapshot().contains("\"apps\":[]"));
    assert_eq!(
        fixture.ports(),
        "go-hello 8100\n",
        "ports are never reclaimed"
    );
}

#[test]
fn structural_rejection_leaves_everything_untouched() {
    let fixture = Fixture::new("reject");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();
    let before = fixture.snapshot();

    fixture.write_apps("apps:\n  - name: BAD NAME\n    image: x\n    port: 1\n");
    assert!(Reconcile::new(fixture.config(), fixture.home.clone())
        .tick()
        .is_err());
    assert_eq!(
        fixture.snapshot(),
        before,
        "state untouched on structural failure"
    );
    assert_eq!(fixture.ports(), "go-hello 8100\n");
}

#[test]
fn local_spec_changes_are_followed() {
    let fixture = Fixture::new("local-spec");
    fixture.write_apps(&with_routes(
        &single_app("local-app", 8150, "local-app.env"),
        &["local-app"],
    ));
    fixture.write_env("local-app", 0o600);

    let first = fixture.tick();
    assert_eq!(first.configured, 1);
    assert_eq!(first.revision.as_deref().unwrap().len(), 16);

    let second_body = format!(
        "{}{}",
        single_app("local-app", 8150, "local-app.env"),
        format!("  - name: second-app\n    image: ghcr.io/x/second-app@sha256:{DIGEST}\n    port: 8151\n    env_file: second-app.env\n")
            .replace("apps:\n", "")
    );
    fixture.write_apps(&with_routes(&second_body, &["local-app", "second-app"]));
    fixture.write_env("second-app", 0o600);

    let second = fixture.tick();
    assert_ne!(
        first.revision, second.revision,
        "a changed spec gets a new revision"
    );
    assert_eq!(second.apps_seen, 2);
    assert_eq!(second.routes, 2);
}

#[test]
fn tick_now_reports_the_summary() {
    let fixture = Fixture::new("tick-now");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    let summary = Reconcile::new(fixture.config(), fixture.home)
        .tick_now()
        .expect("tick");
    assert_eq!(summary.apps_seen, 1);
    assert_eq!(summary.configured, 0);
    assert_eq!(summary.unconfigured, vec!["go-hello".to_string()]);
    assert_eq!(summary.transitioned, vec!["go-hello".to_string()]);
}

#[test]
fn tick_refuses_group_readable_registry_credentials() {
    let fixture = Fixture::new("authmode");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    let path = fixture.home.join(".config/containers/auth.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{}").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let Err(platformd::reconcile::TickError::RegistryAuth(_)) =
        Reconcile::new(fixture.config(), fixture.home).tick()
    else {
        panic!("expected the tick to refuse bad credential modes");
    };
}

#[test]
fn tick_reports_units_missing_from_the_spec() {
    let fixture = Fixture::new("unmanaged");
    fixture.write_apps("apps: []\n");
    let units = platformd::runtime::install::InstallDirs::under_home(&fixture.home);
    std::fs::create_dir_all(&units.user_units).unwrap();
    std::fs::write(units.user_units.join("app-ghost.service"), "unit").unwrap();
    let report = fixture.tick();
    assert_eq!(report.unmanaged, vec!["ghost".to_string()]);
}

#[test]
fn a_relative_helper_socket_is_resolved_against_home() {
    use platform_hpl::Response;
    use platformd::runtime::helper::ApplyOutcome;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    let fixture = Fixture::new("relative-socket");
    fixture.write_apps(&with_routes(
        &single_app("go-hello", 8101, "go-hello.env"),
        &["go-hello"],
    ));
    fixture.write_env("go-hello", 0o600);
    std::fs::write(
        &fixture.config_path,
        "manage_systemd = false\n\
         [spec]\npath = \"apps.yaml\"\n\
         [dns]\nsuffix = \"example.com\"\n\
         [paths]\nports_tbl = \"ports.tbl\"\nenv_files = \"envs\"\n\
         state = \"state.json\"\nsnapshot = \"status.json\"\n\
         helper_socket = \"run/nginx.sock\"\n",
    )
    .expect("fixture: config.toml");

    let socket = fixture.home.join("run/nginx.sock");
    std::fs::create_dir_all(socket.parent().unwrap()).expect("fixture: socket dir");
    let listener = UnixListener::bind(&socket).expect("fixture: stub binds under home");
    let stub = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("fixture: stub accepts the tick");
        let mut reader = BufReader::new(&stream);
        let mut raw = String::new();
        while !raw.ends_with("\n\n") {
            let mut line = String::new();
            if reader
                .read_line(&mut line)
                .expect("fixture: stub reads a line")
                == 0
            {
                break;
            }
            raw.push_str(&line);
        }
        let mut stream = stream;
        stream
            .write_all(Response::Applied.encode().as_bytes())
            .expect("fixture: stub writes the reply");
        stream.flush().expect("fixture: stub flushes the reply");
    });

    let report = fixture.tick();
    stub.join().unwrap();
    assert_eq!(
        report.route_outcome,
        Some(ApplyOutcome::Applied),
        "a relative helper_socket is relative to the home, not the process cwd"
    );
}

#[test]
fn the_api_and_the_reconciler_share_one_state_store() {
    let fixture = Fixture::new("shared-store");
    fixture.write_apps("apps: []\n");
    let api = platformd::context::Api::new(
        fixture.config(),
        fixture.home.clone(),
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        platformd::auth::AuthState::new(
            platformd::auth::Accounts::default(),
            platformd::auth::Sessions::default(),
        ),
    );
    api.store
        .update(&api.state_path(), |state| {
            state.generation = 41;
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("fixture: seed the shared cache");
    std::fs::remove_file(api.state_path()).expect("fixture: drop the file behind the cache");

    let report = Reconcile::for_api(&api).tick().expect("tick");
    assert_eq!(
        report.generation, 41,
        "the tick reads the api's cache instead of a fresh store"
    );
    assert_eq!(
        fixture.state().generation,
        41,
        "the tick persists through the same cache the api reads"
    );
}

#[test]
fn removing_an_app_purges_its_env_and_backups() {
    let fixture = Fixture::new("retention-purge");
    fixture.write_apps(&single_app("go-hello", 8101, "go-hello.env"));
    fixture.write_env("go-hello", 0o600);
    fixture.tick();

    let backups = fixture.home.join(".local/state/platformd/backups/go-hello");
    std::fs::create_dir_all(&backups).expect("backup dir");
    std::fs::write(backups.join("one.tar.gz"), "archive").expect("archive");
    let env = fixture.home.join("envs/go-hello.env");

    fixture.write_apps(&single_app("second-app", 8151, "second-app.env"));
    fixture.write_env("second-app", 0o600);
    let report = fixture.tick();

    assert!(!env.exists(), "the retired env file is deleted");
    assert!(!backups.exists(), "the retired backup directory is deleted");
    assert!(
        report
            .purged
            .iter()
            .any(|line| line.starts_with("go-hello:")),
        "{:?}",
        report.purged
    );
    let state =
        State::load(&fixture.home.join(".local/state/platformd/state.json")).expect("state loads");
    assert!(state.retired.is_empty(), "purged markers are cleared");
}
