use platform_domain::{
    ComponentOverrides, Duration, Health, Kind, Mem, Name, ProjectSource, RepoSlug,
};
use platformd::registry::resolve::{FetchRequest, FetchResponse};
use platformd::runtime::projects::images::pin_with;
use platformd::runtime::projects::{
    convert, pin_contract, ContractApp, ContractError, PinMode, ProjectContract,
};
use platformd::runtime::registry_auth::File;
use std::cell::Cell;
use std::collections::BTreeMap;

fn pinned(repository: &str) -> String {
    format!("{repository}@sha256:{}", "a".repeat(64))
}

fn component(image: String) -> ContractApp {
    ContractApp {
        kind: Kind::Web,
        image: Some(image),
        build: None,
        port: None,
        health: None,
        health_path: None,
        always_on: false,
        links: Vec::new(),
        secrets: false,
        env: Vec::new(),
        volumes: Vec::new(),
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
        components: BTreeMap::new(),
    }
}

#[test]
fn a_web_and_db_contract_converts_to_full_names_with_aliases_and_defaults() {
    let mut web = component(pinned("ghcr.io/acme/web"));
    web.links = vec!["db".to_string()];
    web.secrets = true;
    web.env = vec!["DATABASE_URL".to_string()];
    let mut db = component(pinned("docker.io/library/postgres"));
    db.kind = Kind::Service;
    db.port = Some(5432);
    let contract = contract(vec![("web", web), ("db", db)]);
    let apps = convert(&project(), &contract).expect("test value");
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].name.as_str(), "prospectus-db");
    assert_eq!(apps[1].name.as_str(), "prospectus-web");
    let web = &apps[1];
    assert_eq!(web.port, None);
    assert_eq!(web.container_port(), Some(8080));
    assert_eq!(
        web.links,
        vec![Name::new("prospectus-db").expect("test value")]
    );
    assert_eq!(
        web.link_aliases.get(&Name::new("prospectus-db").unwrap()),
        Some(&"db".to_string())
    );
    assert_eq!(web.link_env_key(&Name::new("prospectus-db").unwrap()), "DB");
    assert_eq!(web.env_file.as_deref(), Some("prospectus-web.env"));
    assert_eq!(
        web.deployment.as_ref().map(Name::as_str),
        Some("prospectus")
    );
    assert_eq!(web.required_env, vec!["DATABASE_URL".to_string()]);
    assert_eq!(web.env.len(), 0);
    assert_eq!(web.health, Health::Http);
    assert_eq!(web.mem, Mem::mib(128));
    assert!((web.cpu - 0.25).abs() < f32::EPSILON);
    assert_eq!(web.idle_timeout, Duration::secs(600));
    assert_eq!(web.cold_start_budget, Duration::secs(15));
    assert_eq!(web.health_path, "/healthz");
    let db = &apps[0];
    assert_eq!(db.port, Some(5432));
    assert_eq!(db.health, Health::Tcp);
    assert_eq!(db.deployment.as_ref().map(Name::as_str), Some("prospectus"));
}

#[test]
fn host_component_overrides_apply_mem_and_cpu_without_contract_changes() {
    let web = component(pinned("ghcr.io/acme/web"));
    let mut source = project();
    source.components.insert(
        "web".to_string(),
        ComponentOverrides {
            mem: Some(Mem::mib(512)),
            cpu: Some(1.0),
            idle_timeout: None,
            cold_start_budget: None,
            backup: None,
            always_on: None,
        },
    );
    let apps = convert(&source, &contract(vec![("web", web)])).expect("convert");
    assert_eq!(apps[0].mem, Mem::mib(512));
    assert!((apps[0].cpu - 1.0).abs() < f32::EPSILON);
}

#[test]
fn web_ports_are_container_ports_and_jobs_forbid_ports() {
    let mut web = component(pinned("ghcr.io/acme/web"));
    web.port = Some(3000);
    let apps = convert(&project(), &contract(vec![("web", web)])).expect("web port 3000");
    assert_eq!(apps[0].port, Some(3000));

    let mut bad_web = component(pinned("ghcr.io/acme/web"));
    bad_web.port = Some(0);
    assert_eq!(
        convert(&project(), &contract(vec![("web", bad_web)])),
        Err(ContractError::BadPort {
            component: "web".to_string(),
            port: 0,
        })
    );

    let mut job = component(pinned("ghcr.io/acme/job"));
    job.kind = Kind::Job;
    job.port = Some(8080);
    assert_eq!(
        convert(&project(), &contract(vec![("job", job)])),
        Err(ContractError::JobPort {
            component: "job".to_string(),
        })
    );
}

#[test]
fn a_service_without_a_port_defaults_to_health_none() {
    let mut worker = component(pinned("ghcr.io/acme/worker"));
    worker.kind = Kind::Service;
    let apps = convert(&project(), &contract(vec![("worker", worker)])).expect("no-port service");
    assert_eq!(apps[0].port, None);
    assert_eq!(apps[0].health, Health::None);
}

#[test]
fn an_unknown_link_is_rejected() {
    let mut web = component(pinned("ghcr.io/acme/web"));
    web.links = vec!["ghost".to_string()];
    assert_eq!(
        convert(&project(), &contract(vec![("web", web)])),
        Err(ContractError::BadLink {
            component: "web".to_string(),
            link: "ghost".to_string(),
        })
    );
}

#[test]
fn env_names_are_checked_against_component_local_injected_variables() {
    let mut web = component(pinned("ghcr.io/acme/web"));
    web.links = vec!["db".to_string()];
    web.env = vec!["port".to_string()];
    let mut db = component(pinned("docker.io/library/postgres"));
    db.kind = Kind::Service;
    db.port = Some(5432);
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
        ),
        Err(ContractError::BadEnvName {
            component: "web".to_string(),
            name: "port".to_string(),
        })
    );

    web.env = vec!["PORT".to_string()];
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
        ),
        Err(ContractError::ReservedEnvName {
            component: "web".to_string(),
            name: "PORT".to_string(),
        })
    );

    web.env = vec!["DB_HOST".to_string()];
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
        ),
        Err(ContractError::ReservedEnvName {
            component: "web".to_string(),
            name: "DB_HOST".to_string(),
        })
    );

    web.env = vec!["DB_PORT".to_string()];
    assert_eq!(
        convert(
            &project(),
            &contract(vec![("web", web.clone()), ("db", db.clone())]),
        ),
        Err(ContractError::ReservedEnvName {
            component: "web".to_string(),
            name: "DB_PORT".to_string(),
        })
    );

    web.env = vec!["DATABASE_URL".to_string()];
    let apps = convert(&project(), &contract(vec![("web", web), ("db", db)])).expect("valid");
    assert_eq!(apps[1].required_env, vec!["DATABASE_URL".to_string()]);
}

#[test]
fn mk_project_minimal_contract_json_parses_validates_and_converts() {
    let raw_json = r#"{
        "version": 1,
        "apps": {
            "web": {
                "build": { "output": "packages.{system}.platformd-web-image" },
                "links": ["db"],
                "env": ["SESSION_SECRET"]
            },
            "db": {
                "image": "docker.io/library/postgres:16@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                "kind": "service",
                "port": 5432
            }
        }
    }"#;
    let parsed: ProjectContract = serde_json::from_str(raw_json).expect("mkProject JSON parses");
    parsed.validate().expect("mkProject contract validates");

    let mut resolved = parsed;
    resolved.apps.get_mut("web").unwrap().build = None;
    resolved.apps.get_mut("web").unwrap().image = Some(format!(
        "localhost/platformd/prospectus-web:{}",
        "b".repeat(64)
    ));
    let apps = convert(&project(), &resolved).expect("converts cleanly");
    let web = apps
        .iter()
        .find(|a| a.name.as_str() == "prospectus-web")
        .unwrap();
    assert_eq!(web.container_port(), Some(8080));
    assert_eq!(web.health, Health::Http);
    assert_eq!(web.link_env_key(&Name::new("prospectus-db").unwrap()), "DB");
    assert_eq!(web.required_env, vec!["SESSION_SECRET".to_string()]);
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
        ("web", component(raw.to_string())),
        ("worker", component(raw.to_string())),
    ]);
    pin_contract(&mut spec, &File::default(), PinMode::Cached).expect("test value");
    assert_eq!(spec.apps["web"].image.as_deref(), Some(seeded.as_str()));
    assert_eq!(spec.apps["worker"].image.as_deref(), Some(seeded.as_str()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn pin_contract_reports_a_bad_image() {
    let mut spec = contract(vec![("web", component("not an image".to_string()))]);
    let result = pin_contract(&mut spec, &File::default(), PinMode::Cached);
    assert!(matches!(result, Err(ContractError::BadImage { .. })));
}

#[test]
fn contract_validation_checks_version_and_component_count() {
    let mut spec = contract(vec![("web", component(pinned("r/a")))]);
    spec.version = 2;
    assert_eq!(spec.validate(), Err(ContractError::BadVersion { got: 2 }));
    let empty = ProjectContract {
        version: 1,
        apps: BTreeMap::new(),
    };
    assert_eq!(
        empty.validate(),
        Err(ContractError::ComponentCount { got: 0 })
    );
    assert_eq!(
        contract(vec![("Web", component(pinned("r/a")))]).validate(),
        Err(ContractError::BadComponent {
            component: "Web".to_string(),
        })
    );
}

#[test]
fn build_contract_enforces_xor_and_resolves_through_cached_project() {
    use platformd::runtime::projects::{convert::preview, BuildSpec, CachedProject};

    let mut missing = component(pinned("r/a"));
    missing.image = None;
    missing.build = None;
    assert_eq!(
        contract(vec![("web", missing)]).validate(),
        Err(ContractError::MissingSource {
            component: "web".to_string(),
        })
    );

    let mut both = component(pinned("r/a"));
    both.build = Some(BuildSpec {
        output: "packages.x86_64-linux.image".to_string(),
    });
    assert_eq!(
        contract(vec![("web", both)]).validate(),
        Err(ContractError::TwoSources {
            component: "web".to_string(),
        })
    );

    let mut bad_out = component(pinned("r/a"));
    bad_out.image = None;
    bad_out.build = Some(BuildSpec {
        output: "packages.-bad.image".to_string(),
    });
    assert!(matches!(
        contract(vec![("web", bad_out)]).validate(),
        Err(ContractError::BadBuildOutput { .. })
    ));

    let mut build_app = component(pinned("r/a"));
    build_app.image = None;
    build_app.build = Some(BuildSpec {
        output: "packages.{system}.image".to_string(),
    });
    let raw_contract = contract(vec![("web", build_app)]);
    raw_contract.validate().expect("valid build contract");

    assert_eq!(
        convert(&project(), &raw_contract),
        Err(ContractError::MissingImage {
            component: "web".to_string(),
        })
    );

    let preview_apps = preview(&project(), &raw_contract).expect("preview");
    assert_eq!(preview_apps.len(), 1);
    assert_eq!(preview_apps[0].component, "web");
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
