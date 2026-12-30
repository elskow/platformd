use platform_domain::{Duration, Health, Kind, Mem, Name, Profile, ProjectSource, RepoSlug};
use platformd::registry::resolve::{FetchRequest, FetchResponse};
use platformd::runtime::projects::images::pin_with;
use platformd::runtime::projects::{
    convert, pin_contract, ContractApp, ContractError, PinMode, PortAllocator, ProjectContract,
};
use platformd::runtime::registry_auth::File;
use platformd::runtime::Ports;
use std::cell::Cell;
use std::path::PathBuf;

fn pinned(repository: &str) -> String {
    format!("{repository}@sha256:{}", "a".repeat(64))
}

fn component(profile: Profile, image: String) -> ContractApp {
    ContractApp {
        kind: Kind::Web,
        profile,
        image: Some(image),
        build: None,
        port: None,
        health: None,
        mem: None,
        cpu: None,
        idle_timeout: None,
        cold_start_budget: None,
        health_path: None,
        links: Vec::new(),
        secrets: false,
        env: Vec::new(),
        volumes: Vec::new(),
        backup: None,
    }
}

fn contract(apps: Vec<(&str, ContractApp)>) -> ProjectContract {
    ProjectContract {
        version: 1,
        apps: apps
            .into_iter()
            .map(|(key, app)| (key.to_string(), app))
            .collect(),
    }
}

fn project() -> ProjectSource {
    ProjectSource {
        name: Name::new("prospectus").expect("test value"),
        repo: RepoSlug::new("acme/prospectus").expect("test value"),
        branch: "main".to_string(),
        path: String::new(),
        quota_mib: None,
        quota_apps: None,
    }
}

fn ledger_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("platformd-projects-{tag}-{}", std::process::id()))
}

fn ledger(tag: &str, ports: &[u16]) -> Ports {
    let entries: Vec<(String, u16)> = ports
        .iter()
        .map(|port| (format!("app{port}"), *port))
        .collect();
    ledger_entries(tag, &entries)
}

fn ledger_entries(tag: &str, entries: &[(String, u16)]) -> Ports {
    use std::fmt::Write as _;
    let dir = ledger_path(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test dir");
    let path = dir.join("ports.tbl");
    let mut body = String::new();
    for (name, port) in entries {
        writeln!(body, "{name} {port}").expect("write ledger line");
    }
    std::fs::write(&path, body).expect("write ledger");
    Ports::load(&path).expect("load ledger")
}

fn web_name() -> Name {
    Name::new("prospectus-web").expect("test value")
}

#[test]
fn a_web_and_db_contract_converts_to_full_names() {
    let mut web = component(Profile::Go, pinned("ghcr.io/acme/web"));
    web.links = vec!["db".to_string()];
    web.secrets = true;
    web.env = vec!["DATABASE_URL".to_string()];
    let mut db = component(Profile::Generic, pinned("docker.io/library/postgres"));
    db.kind = Kind::Service;
    db.port = Some(5432);
    let contract = contract(vec![("web", web), ("db", db)]);
    let ledger = ledger("convert", &[]);
    let mut allocator = PortAllocator::new(&ledger, []);
    let apps = convert(&project(), &contract, &mut allocator).expect("test value");
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].name.as_str(), "prospectus-db");
    assert_eq!(apps[1].name.as_str(), "prospectus-web");
    let web = &apps[1];
    assert_eq!(web.port.get(), 8100);
    assert_eq!(
        web.links,
        vec![Name::new("prospectus-db").expect("test value")]
    );
    assert_eq!(web.env_file.as_deref(), Some("prospectus-web.env"));
    assert_eq!(
        web.deployment.as_ref().map(Name::as_str),
        Some("prospectus")
    );
    assert_eq!(web.required_env, vec!["DATABASE_URL".to_string()]);
    assert!(web.env.is_empty());
    assert_eq!(web.health, Health::Http);
    assert_eq!(web.mem, Mem::mib(64));
    assert!((web.cpu - 0.25).abs() < f32::EPSILON);
    assert_eq!(web.idle_timeout, Duration::secs(600));
    assert_eq!(web.cold_start_budget, Duration::secs(15));
    assert_eq!(web.health_path, "/healthz");
    let db = &apps[0];
    assert_eq!(db.port.get(), 5432);
    assert_eq!(db.health, Health::Tcp);
    assert_eq!(db.deployment.as_ref().map(Name::as_str), Some("prospectus"));
}

#[test]
fn explicit_ports_are_honored_and_recorded_ports_stick() {
    let mut web = component(Profile::Go, pinned("ghcr.io/acme/web"));
    web.port = Some(8123);
    let spec = contract(vec![("web", web.clone())]);
    let empty = ledger("explicit-empty", &[]);
    let mut allocator = PortAllocator::new(&empty, []);
    let apps = convert(&project(), &spec, &mut allocator).expect("test value");
    assert_eq!(apps[0].port.get(), 8123);

    let recorded = ledger_entries("explicit-recorded", &[("prospectus-web".to_string(), 8123)]);
    let mut allocator = PortAllocator::new(&recorded, []);
    let apps = convert(&project(), &spec, &mut allocator).expect("test value");
    assert_eq!(apps[0].port.get(), 8123);

    let mut omitted = component(Profile::Go, pinned("ghcr.io/acme/web"));
    omitted.port = None;
    let mut allocator = PortAllocator::new(&recorded, []);
    let apps = convert(
        &project(),
        &contract(vec![("web", omitted)]),
        &mut allocator,
    )
    .expect("test value");
    assert_eq!(apps[0].port.get(), 8123);

    let mut changed = web;
    changed.port = Some(8124);
    let mut allocator = PortAllocator::new(&recorded, []);
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", changed)]),
            &mut allocator
        ),
        Err(ContractError::PortChanged {
            name: web_name(),
            recorded: 8123,
            requested: 8124,
        })
    );
}

#[test]
fn a_full_pool_is_exhausted() {
    let ports: Vec<u16> = (8100..=8199).collect();
    let full = ledger("full", &ports);
    let mut allocator = PortAllocator::new(&full, []);
    assert_eq!(
        allocator.allocate(&web_name(), None),
        Err(ContractError::PoolExhausted)
    );
}

#[test]
fn ports_outside_the_pool_are_rejected() {
    let mut web = component(Profile::Go, pinned("ghcr.io/acme/web"));
    web.port = Some(9000);
    let empty = ledger("outside", &[]);
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(&project(), &contract(vec![("web", web)]), &mut allocator),
        Err(ContractError::OutsidePool { port: 9000 })
    );
}

#[test]
fn a_service_without_a_port_is_missing_one() {
    let mut db = component(Profile::Generic, pinned("docker.io/library/postgres"));
    db.kind = Kind::Service;
    let empty = ledger("missing-port", &[]);
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(&project(), &contract(vec![("db", db)]), &mut allocator),
        Err(ContractError::MissingPort {
            component: "db".to_string(),
        })
    );
}

#[test]
fn an_unknown_link_is_rejected() {
    let mut web = component(Profile::Go, pinned("ghcr.io/acme/web"));
    web.links = vec!["ghost".to_string()];
    let empty = ledger("bad-link", &[]);
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(&project(), &contract(vec![("web", web)]), &mut allocator),
        Err(ContractError::BadLink {
            component: "web".to_string(),
            link: "ghost".to_string(),
        })
    );
}

#[test]
fn env_names_are_checked_against_injected_variables() {
    let empty = ledger("env-names", &[]);
    let mut web = component(Profile::Go, pinned("ghcr.io/acme/web"));
    web.links = vec!["db".to_string()];
    web.env = vec!["port".to_string()];
    let mut db = component(Profile::Generic, pinned("docker.io/library/postgres"));
    db.kind = Kind::Service;
    db.port = Some(5432);
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
            &mut allocator
        ),
        Err(ContractError::BadEnvName {
            component: "web".to_string(),
            name: "port".to_string(),
        })
    );

    web.env = vec!["PORT".to_string()];
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
            &mut allocator
        ),
        Err(ContractError::ReservedEnvName {
            component: "web".to_string(),
            name: "PORT".to_string(),
        })
    );

    web.env = vec!["PROSPECTUS_DB_HOST".to_string()];
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
            &mut allocator
        ),
        Err(ContractError::ReservedEnvName {
            component: "web".to_string(),
            name: "PROSPECTUS_DB_HOST".to_string(),
        })
    );

    web.env = vec!["DATABASE_URL".to_string()];
    let mut allocator = PortAllocator::new(&empty, []);
    let apps = convert(
        &project(),
        &contract(vec![("web", web), ("db", db)]),
        &mut allocator,
    )
    .expect("test value");
    assert_eq!(apps[1].required_env, vec!["DATABASE_URL".to_string()]);
}

fn fetcher<'a>(
    calls: &'a Cell<usize>,
    digest: &str,
) -> impl Fn(FetchRequest) -> Result<FetchResponse, String> + 'a {
    let header = digest.to_string();
    move |_request| {
        calls.set(calls.get() + 1);
        Ok(FetchResponse {
            status: 200,
            headers: vec![("Docker-Content-Digest".to_string(), header.clone())],
            body: String::new(),
        })
    }
}

#[test]
fn a_digest_passes_through_without_a_fetch() {
    let calls = Cell::new(0);
    let fetch = fetcher(&calls, "sha256:unused");
    let raw = pinned("ghcr.io/acme/web");
    let pinned_out = pin_with(&raw, None, PinMode::Fresh, &fetch).expect("test value");
    assert_eq!(pinned_out, raw);
    assert_eq!(calls.get(), 0);
}

#[test]
fn a_tag_resolves_to_a_digest_through_the_fake_fetch() {
    let calls = Cell::new(0);
    let fetch = fetcher(&calls, "sha256:abc123");
    let pinned_out =
        pin_with("ghcr.io/acme/pin-tag:1", None, PinMode::Fresh, &fetch).expect("test value");
    assert_eq!(pinned_out, "ghcr.io/acme/pin-tag:1@sha256:abc123");
    assert_eq!(calls.get(), 1);
}

#[test]
fn cached_pins_reuse_the_process_cache_and_fresh_does_not() {
    let raw = "ghcr.io/acme/cache-probe:7";
    let calls = Cell::new(0);
    let fetch = fetcher(&calls, "sha256:cached");
    let first = pin_with(raw, None, PinMode::Cached, &fetch).expect("test value");
    let second = pin_with(raw, None, PinMode::Cached, &fetch).expect("test value");
    assert_eq!(first, second);
    assert_eq!(calls.get(), 1);
    let fresh = fetcher(&calls, "sha256:fresh");
    let third = pin_with(raw, None, PinMode::Fresh, &fresh).expect("test value");
    assert_eq!(third, format!("{raw}@sha256:fresh"));
    assert_eq!(calls.get(), 2);
}

#[test]
fn pin_contract_rewrites_every_component() {
    let raw = "ghcr.io/acme/contract-probe:9";
    let calls = Cell::new(0);
    let fetch = fetcher(&calls, "sha256:contract");
    let seeded = pin_with(raw, None, PinMode::Cached, &fetch).expect("test value");
    assert_eq!(calls.get(), 1);
    let mut spec = contract(vec![
        ("web", component(Profile::Go, raw.to_string())),
        ("worker", component(Profile::Generic, raw.to_string())),
    ]);
    pin_contract(&mut spec, &File::default(), PinMode::Cached).expect("test value");
    assert_eq!(spec.apps["web"].image.as_deref(), Some(seeded.as_str()));
    assert_eq!(spec.apps["worker"].image.as_deref(), Some(seeded.as_str()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn pin_contract_reports_a_bad_image() {
    let mut spec = contract(vec![(
        "web",
        component(Profile::Go, "not an image".to_string()),
    )]);
    let result = pin_contract(&mut spec, &File::default(), PinMode::Cached);
    assert!(matches!(result, Err(ContractError::BadImage { .. })));
}

#[test]
fn contract_validation_checks_version_and_component_count() {
    let mut spec = contract(vec![("web", component(Profile::Go, pinned("r/a")))]);
    spec.version = 2;
    assert_eq!(spec.validate(), Err(ContractError::BadVersion { got: 2 }));
    let empty = ProjectContract {
        version: 1,
        apps: std::collections::BTreeMap::new(),
    };
    assert_eq!(
        empty.validate(),
        Err(ContractError::ComponentCount { got: 0 })
    );
    assert_eq!(
        contract(vec![("Web", component(Profile::Go, pinned("r/a")))]).validate(),
        Err(ContractError::BadComponent {
            component: "Web".to_string(),
        })
    );
}

#[test]
fn build_contract_enforces_xor_and_resolves_through_cached_project() {
    use platformd::runtime::projects::{convert::preview, BuildSpec, CachedProject};
    use std::collections::BTreeMap;

    let mut missing = component(Profile::Go, pinned("r/a"));
    missing.image = None;
    missing.build = None;
    assert_eq!(
        contract(vec![("web", missing)]).validate(),
        Err(ContractError::MissingSource {
            component: "web".to_string(),
        })
    );

    let mut both = component(Profile::Go, pinned("r/a"));
    both.build = Some(BuildSpec {
        output: "packages.x86_64-linux.image".to_string(),
    });
    assert_eq!(
        contract(vec![("web", both)]).validate(),
        Err(ContractError::TwoSources {
            component: "web".to_string(),
        })
    );

    let mut bad_out = component(Profile::Go, pinned("r/a"));
    bad_out.image = None;
    bad_out.build = Some(BuildSpec {
        output: "packages.-bad.image".to_string(),
    });
    assert!(matches!(
        contract(vec![("web", bad_out)]).validate(),
        Err(ContractError::BadBuildOutput { .. })
    ));

    let mut build_app = component(Profile::Go, pinned("r/a"));
    build_app.image = None;
    build_app.build = Some(BuildSpec {
        output: "packages.{system}.image".to_string(),
    });
    let raw_contract = contract(vec![("web", build_app)]);
    raw_contract.validate().expect("valid build contract");

    let empty = ledger("build-convert", &[]);
    let mut allocator = PortAllocator::new(&empty, []);
    assert_eq!(
        convert(&project(), &raw_contract, &mut allocator),
        Err(ContractError::MissingImage {
            component: "web".to_string(),
        })
    );

    let mut allocator = PortAllocator::new(&empty, []);
    let preview_apps = preview(&project(), &raw_contract, &mut allocator).expect("preview");
    assert_eq!(preview_apps.len(), 1);
    assert_eq!(preview_apps[0].image, None);

    let local = format!("localhost/platformd/prospectus-web:{}", "b".repeat(64));
    let cached = CachedProject {
        contract: serde_json::to_value(&raw_contract).expect("serialize"),
        pinned_images: BTreeMap::from([("web".to_string(), local.clone())]),
        apps_yaml: String::new(),
        commit: "0123456789abcdef0123456789abcdef01234567".to_string(),
        nar_hash: None,
        evaluated_at: 1,
    };
    let resolved = cached.contract().expect("resolved contract validates");
    assert_eq!(resolved.apps["web"].image.as_deref(), Some(local.as_str()));
    assert_eq!(resolved.apps["web"].build, None);
}
