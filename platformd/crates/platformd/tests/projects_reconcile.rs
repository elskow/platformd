use platform_domain::{Kind, Lifecycle, Name};
use platformd::reconcile::report::Report;
use platformd::reconcile::Reconcile;
use platformd::runtime::config::Config;
use platformd::runtime::install::InstallDirs;
use platformd::runtime::projects::{Cache, CachedProject, ProjectStatus, Projects};
use platformd::runtime::workloads::{State, WorkloadState};
use platformd::runtime::Dirs;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

struct Fixture {
    home: PathBuf,
    config_path: PathBuf,
}

impl Fixture {
    fn managed(tag: &str) -> Self {
        Self::build(tag, "true")
    }

    fn unmanaged(tag: &str) -> Self {
        Self::build(tag, "false")
    }

    fn build(tag: &str, manage_systemd: &str) -> Self {
        let home = std::env::temp_dir().join(format!("platformd-pr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).expect("fixture: home");
        let config_path = home.join("config.toml");
        std::fs::write(
            &config_path,
            format!(
                "manage_systemd = {manage_systemd}\n\
                 [spec]\npath = \"apps.yaml\"\n\
                 [paths]\nports_tbl = \"ports.tbl\"\nenv_files = \"envs\"\n\
                 snapshot = \"status.json\"\nhelper_socket = \"h.sock\"\n\
                 [dns]\nsuffix = \"helmyl.com\"\n"
            ),
        )
        .expect("fixture: config.toml");
        Fixture { home, config_path }
    }

    fn config(&self) -> Config {
        Config::load(&self.config_path).expect("fixture: config loads")
    }

    fn write_apps(&self, body: &str) {
        std::fs::write(self.home.join("apps.yaml"), body).expect("fixture: write apps.yaml");
    }

    fn cache(&self) -> Cache {
        Cache::new(self.home.join(".local/state/platformd/projects"))
    }

    fn state_path(&self) -> PathBuf {
        self.home.join(".local/state/platformd/state.json")
    }

    fn install_dirs(&self) -> InstallDirs {
        InstallDirs::from_config(&self.home, &self.home.join("envs"))
    }

    fn reconcile(&self) -> Reconcile {
        Reconcile::new(self.config(), self.home.clone())
    }

    fn reconcile_with_projects(&self) -> Reconcile {
        let config = self.config();
        let dirs = Dirs::new(&self.home, &config.paths);
        let projects = Projects::start(&config, &dirs, Arc::new(AtomicBool::new(false)));
        Reconcile::with_projects(config, self.home.clone(), projects)
    }
}

fn project_apps(rows: &[(&str, u16, &str)]) -> String {
    let mut body = String::from("apps:\n");
    for (name, port, kind) in rows {
        let extra = if *kind == "web" {
            ""
        } else {
            "    kind: service\n    health: tcp\n"
        };
        let _ = writeln!(
            body,
            "  - name: {name}\n{extra}    profile: generic\n    image: ghcr.io/acme/{name}@sha256:{DIGEST}\n    port: {port}\n    deployment: prospectus\n    mem: 128MiB"
        );
    }
    body
}

fn fleet_yaml(local: Option<(&str, u16)>, routes: &[(&str, &str)]) -> String {
    let mut body = match local {
        Some((name, port)) => format!(
            "apps:\n  - name: {name}\n    profile: go\n    image: ghcr.io/x/{name}@sha256:{DIGEST}\n    port: {port}\n"
        ),
        None => String::from("apps: []\n"),
    };
    body.push_str(
        "projects:\n  - name: prospectus\n    repo: acme/repo\n    branch: main\n    path: deploy\n    quota_mib: 512\n    quota_apps: 3\n",
    );
    if !routes.is_empty() {
        body.push_str("routes:\n");
        for (name, host) in routes {
            let _ = writeln!(body, "  - name: {name}\n    host: {host}");
        }
    }
    body
}

fn write_cache(fixture: &Fixture, apps_yaml: String) {
    let name = Name::new("prospectus").expect("project name");
    let cache = fixture.cache();
    cache
        .write(
            &name,
            &CachedProject {
                contract: serde_json::json!({ "version": 1, "apps": {} }),
                pinned_images: BTreeMap::new(),
                apps_yaml,
                commit: COMMIT.into(),
                nar_hash: None,
                evaluated_at: 1_700_000_000,
            },
        )
        .expect("cache write");
    cache
        .write_status(
            &name,
            &ProjectStatus {
                last_attempt: u64::MAX,
                last_error: None,
                commit: Some(COMMIT.into()),
                evaluated_at: Some(1_700_000_000),
            },
        )
        .expect("status write");
}

fn seed_state(fixture: &Fixture, rows: &[(&str, u16, Kind, Option<&str>)]) {
    let mut state = State {
        generation: 1,
        ..State::default()
    };
    for (name, port, kind, deployment) in rows {
        state.workloads.insert(
            (*name).to_string(),
            WorkloadState {
                lifecycle: if *kind == Kind::Web {
                    Lifecycle::Asleep
                } else {
                    Lifecycle::Running
                },
                port: *port,
                kind: *kind,
                deployment: deployment.map(str::to_string),
                missing_env_file: None,
                since: platformd::unix_now(),
                last_active: 0,
                last_bridge_cpu_usec: 0,
            },
        );
    }
    state.store(&fixture.state_path()).expect("seed state");
}

fn capture_helper(fixture: &Fixture) -> std::thread::JoinHandle<String> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    let socket = fixture.home.join("h.sock");
    std::fs::create_dir_all(socket.parent().expect("socket dir")).expect("fixture: socket dir");
    let listener = UnixListener::bind(&socket).expect("fixture: stub binds");
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("fixture: stub accepts");
        let mut reader = BufReader::new(&stream);
        let mut raw = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).expect("fixture: read") == 0 {
                break;
            }
            raw.push_str(&line);
            if line == "\n" {
                break;
            }
        }
        let mut stream = stream;
        stream
            .write_all(platform_hpl::Response::Applied.encode().as_bytes())
            .expect("fixture: reply");
        stream.flush().expect("fixture: flush");
        raw
    })
}

fn no_transition(report: &Report, name: &str) {
    assert!(
        !report
            .transitions
            .iter()
            .any(|transition| transition.name.as_str() == name),
        "{name} must not transition: {:?}",
        report.transitions
    );
}

#[test]
fn a_project_cache_installs_units_and_a_deployment_target() {
    let fixture = Fixture::managed("install");
    fixture.write_apps(&fleet_yaml(Some(("go-hello", 8100)), &[]));
    write_cache(
        &fixture,
        project_apps(&[
            ("prospectus-web", 8120, "web"),
            ("prospectus-db", 5432, "service"),
        ]),
    );
    seed_state(
        &fixture,
        &[
            ("go-hello", 8100, Kind::Web, None),
            ("prospectus-web", 8120, Kind::Web, Some("prospectus")),
            ("prospectus-db", 5432, Kind::Service, Some("prospectus")),
        ],
    );

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("project tick");
    let dirs = fixture.install_dirs();
    let web = dirs
        .paths_for(&Name::new("prospectus-web").unwrap())
        .container;
    let db = dirs
        .paths_for(&Name::new("prospectus-db").unwrap())
        .container;
    let web_unit = std::fs::read_to_string(&web).expect("web container unit");
    assert!(
        web_unit.contains(&format!(
            "Image=ghcr.io/acme/prospectus-web@sha256:{DIGEST}"
        )),
        "{web_unit}"
    );
    assert!(web_unit.contains("PartOf=deployment-prospectus.target"));
    let db_unit = std::fs::read_to_string(&db).expect("db container unit");
    assert!(!db_unit.contains("PublishPort"), "{db_unit}");
    let target = std::fs::read_to_string(dirs.deployment_target_path("prospectus"))
        .expect("deployment target");
    assert!(
        target.contains(&format!(
            "# rendered by platformd from apps.yaml @ {COMMIT}"
        )),
        "{target}"
    );
    assert!(
        target.contains("Description=Deployment prospectus"),
        "{target}"
    );
    assert!(dirs
        .paths_for(&Name::new("go-hello").unwrap())
        .container
        .is_file());
    let reinstalled: Vec<&str> = report.reinstalled.iter().map(Name::as_str).collect();
    assert!(reinstalled.contains(&"prospectus-web"), "{reinstalled:?}");
}

#[test]
fn a_stale_project_freezes_its_last_good_units() {
    let fixture = Fixture::unmanaged("freeze");
    fixture.write_apps(&fleet_yaml(Some(("go-hello", 8100)), &[]));
    write_cache(
        &fixture,
        project_apps(&[
            ("prospectus-web", 8120, "web"),
            ("prospectus-db", 5432, "service"),
        ]),
    );
    let dirs = fixture.install_dirs();
    let web = dirs
        .paths_for(&Name::new("prospectus-web").unwrap())
        .container;

    fixture
        .reconcile_with_projects()
        .tick()
        .expect("first project tick");
    let before = std::fs::read_to_string(&web).expect("installed project unit");

    write_cache(
        &fixture,
        project_apps(&[
            ("prospectus-web", 8120, "web"),
            ("prospectus-db", 5432, "service"),
            ("prospectus-worker", 5433, "service"),
            ("prospectus-cache", 5434, "service"),
        ]),
    );
    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("stale project tick");

    assert_eq!(
        std::fs::read_to_string(&web).expect("frozen unit"),
        before,
        "a stale project's units must not be rewritten"
    );
    no_transition(&report, "prospectus-web");
    no_transition(&report, "prospectus-db");
    assert!(dirs
        .lastgood_dir(&Name::new("prospectus-web").unwrap())
        .is_dir());
    assert!(!report
        .installed
        .iter()
        .any(|name| name.as_str().starts_with("prospectus")));
    assert_eq!(report.stale_projects, vec!["prospectus".to_string()]);
    assert!(
        report
            .project_errors
            .iter()
            .any(|error| error.starts_with("prospectus:")),
        "{:?}",
        report.project_errors
    );
    assert!(
        dirs.paths_for(&Name::new("go-hello").unwrap())
            .container
            .is_file(),
        "local apps still reconcile"
    );
}

#[test]
fn a_project_over_quota_is_stale_and_local_apps_still_apply() {
    let fixture = Fixture::unmanaged("quota");
    fixture.write_apps(&fleet_yaml(Some(("go-hello", 8100)), &[]));
    write_cache(
        &fixture,
        project_apps(&[
            ("prospectus-web", 8120, "web"),
            ("prospectus-db", 5432, "service"),
            ("prospectus-a", 5433, "service"),
            ("prospectus-b", 5434, "service"),
        ]),
    );

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("quota tick");
    let dirs = fixture.install_dirs();
    assert!(!dirs
        .paths_for(&Name::new("prospectus-web").unwrap())
        .container
        .exists());
    assert!(dirs
        .paths_for(&Name::new("go-hello").unwrap())
        .container
        .is_file());
    assert_eq!(report.stale_projects, vec!["prospectus".to_string()]);
    assert!(
        report
            .project_errors
            .iter()
            .any(|error| error.contains("more than 3 components")),
        "{:?}",
        report.project_errors
    );
}

#[test]
fn project_routes_are_opt_in() {
    let fixture = Fixture::unmanaged("no-route");
    fixture.write_apps(&fleet_yaml(None, &[]));
    write_cache(&fixture, project_apps(&[("prospectus-web", 8120, "web")]));
    let helper = capture_helper(&fixture);

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("route tick");
    let request = helper.join().expect("helper thread");
    assert_eq!(report.routes, 0);
    assert!(!request.contains("prospectus-web"), "{request}");
}

#[test]
fn one_route_entry_publishes_the_project_app() {
    let fixture = Fixture::unmanaged("route");
    fixture.write_apps(&fleet_yaml(
        None,
        &[("prospectus-web", "prospectus.helmyl.com")],
    ));
    write_cache(&fixture, project_apps(&[("prospectus-web", 8120, "web")]));
    let helper = capture_helper(&fixture);

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("route tick");
    let request = helper.join().expect("helper thread");
    assert_eq!(report.routes, 1);
    assert!(
        request.contains("prospectus-web prospectus.helmyl.com 8120"),
        "{request}"
    );
}

#[test]
fn a_local_name_clash_skips_only_the_project() {
    let fixture = Fixture::unmanaged("clash");
    fixture.write_apps(&fleet_yaml(Some(("prospectus-web", 8100)), &[]));
    write_cache(
        &fixture,
        project_apps(&[
            ("prospectus-web", 8120, "web"),
            ("prospectus-db", 5432, "service"),
        ]),
    );

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("clash tick");
    let dirs = fixture.install_dirs();
    assert!(dirs
        .paths_for(&Name::new("prospectus-web").unwrap())
        .container
        .is_file());
    assert!(!dirs
        .paths_for(&Name::new("prospectus-db").unwrap())
        .container
        .exists());
    assert!(
        report
            .project_errors
            .iter()
            .any(|error| error.contains("already in the fleet")),
        "{:?}",
        report.project_errors
    );
}

#[test]
fn a_project_without_a_cache_reports_not_synced() {
    let fixture = Fixture::unmanaged("pending");
    fixture.write_apps(&fleet_yaml(None, &[]));
    fixture
        .cache()
        .write_status(
            &Name::new("prospectus").unwrap(),
            &ProjectStatus {
                last_attempt: u64::MAX,
                last_error: None,
                commit: None,
                evaluated_at: None,
            },
        )
        .expect("status write");

    let report = fixture
        .reconcile_with_projects()
        .tick()
        .expect("pending tick");
    assert_eq!(
        report.project_errors,
        vec!["prospectus: not synced yet".to_string()]
    );
    assert_eq!(report.stale_projects, vec!["prospectus".to_string()]);
    assert_eq!(report.installed.len(), 0);
}

#[test]
fn the_spec_revision_tracks_apps_yaml() {
    let fixture = Fixture::unmanaged("revision");
    fixture.write_apps(&format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8100\n"
    ));
    let first = fixture.reconcile().tick().expect("first tick");
    let revision = first.revision.expect("a revision");
    assert_eq!(revision.len(), 16);
    assert!(revision.bytes().all(|byte| byte.is_ascii_hexdigit()));

    fixture.write_apps(&format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8100\n    mem: 192MiB\n"
    ));
    let second = fixture.reconcile().tick().expect("second tick");
    let changed = second.revision.expect("a revision");
    assert_eq!(changed.len(), 16);
    assert_ne!(revision, changed);
}
