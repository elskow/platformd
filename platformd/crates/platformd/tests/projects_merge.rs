use platform_domain::{render, App, FleetSpec, Limits, Name, ProjectSource, RepoSlug, RouteSource};
use platformd::runtime::projects::merge::{local_only, merge, MergeError, Origin};
use platformd::runtime::projects::{Cache, CachedProject};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn digest_image(name: &str) -> String {
    format!("ghcr.io/acme/{name}@{DIGEST}")
}

fn apps_yaml(rows: &[(&str, Option<u16>, &str)]) -> String {
    let mut body = String::from("apps:\n");
    for (name, port, kind) in rows {
        let extra = if *kind == "web" {
            String::new()
        } else {
            format!("    kind: {kind}\n")
        };
        let port_line = port.map_or_else(String::new, |p| format!("    port: {p}\n"));
        let _ = writeln!(
            body,
            "  - name: {name}\n{extra}    image: {}\n{port_line}    mem: 128MiB",
            digest_image(name)
        );
    }
    body
}

fn apps(rows: &[(&str, Option<u16>, &str)]) -> Vec<App> {
    platform_domain::parse(&apps_yaml(rows)).expect("fixture apps")
}

fn project(name: &str, quota_mib: u32, quota_apps: usize) -> ProjectSource {
    ProjectSource {
        name: Name::new(name).expect("name"),
        repo: RepoSlug::new("acme/repo").expect("repo"),
        branch: "main".into(),
        path: "deploy".into(),
        quota_mib: Some(quota_mib),
        quota_apps: Some(quota_apps),
        components: BTreeMap::new(),
    }
}

fn cached(root: &Path, name: &str, rows: &[(&str, Option<u16>, &str)], apps_yaml: Option<&str>) {
    let cache = Cache::new(root.to_path_buf());
    let yaml = apps_yaml.map_or_else(|| apps_yaml_of(rows), str::to_string);
    cache
        .write(
            &Name::new(name).expect("name"),
            &CachedProject {
                contract: serde_json::json!({ "version": 1, "apps": {} }),
                pinned_images: BTreeMap::from([("web".to_string(), digest_image("web"))]),
                apps_yaml: yaml,
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
                nar_hash: Some("sha256-abc".into()),
                evaluated_at: 1_700_000_000,
            },
        )
        .expect("cache write");
}

fn apps_yaml_of(rows: &[(&str, Option<u16>, &str)]) -> String {
    render(&apps(rows))
}

fn limits(max_apps: usize, budget_mib: u32) -> Limits {
    Limits {
        max_apps: NonZeroUsize::new(max_apps).expect("slots"),
        budget_mib,
        enforce_limits: true,
    }
}

fn home(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("platformd-merge-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("home");
    path
}

fn spec(apps: Vec<App>, projects: Vec<ProjectSource>, routes: Vec<RouteSource>) -> FleetSpec {
    FleetSpec {
        apps,
        projects,
        routes,
    }
}

fn route(name: &str, host: Option<&str>) -> RouteSource {
    RouteSource {
        name: Name::new(name).expect("route name"),
        host: host.map(|value| platform_domain::Host::new(value).expect("host")),
        disabled: false,
    }
}

fn merge_test(
    spec: FleetSpec,
    cache: &Cache,
    limits: Limits,
    quota: platform_domain::QuotaDefaults,
) -> Result<platformd::runtime::projects::Fleet, MergeError> {
    merge(spec, cache, limits, quota)
}

#[test]
fn merges_local_and_project_apps() {
    let root = home("merge");
    cached(
        &root,
        "prospectus",
        &[
            ("prospectus-web", None, "web"),
            ("prospectus-db", Some(5432), "service"),
        ],
        None,
    );
    let fleet = merge_test(
        spec(
            apps(&[("go-hello", None, "web")]),
            vec![project("prospectus", 512, 3)],
            vec![
                route("go-hello", Some("hello.example.com")),
                route("prospectus-web", None),
            ],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults { mib: 256, apps: 4 },
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 3);
    assert_eq!(fleet.errors, Vec::<String>::new());
    assert_eq!(fleet.stale, Vec::new());
    assert_eq!(
        fleet.origins[&Name::new("prospectus-web").unwrap()],
        Origin::Project("prospectus".into())
    );
    assert_eq!(
        fleet.origins[&Name::new("go-hello").unwrap()],
        Origin::Local
    );
    assert_eq!(
        fleet.revisions[&Name::new("prospectus-db").unwrap()],
        "0123456789abcdef0123456789abcdef01234567"
    );
    assert!(!fleet
        .revisions
        .contains_key(&Name::new("go-hello").unwrap()));
    assert_eq!(fleet.routes.len(), 2);
}

#[test]
fn projects_and_local_services_may_share_native_ports() {
    let root = home("native-ports");
    cached(
        &root,
        "prospectus",
        &[
            ("prospectus-web", None, "web"),
            ("prospectus-db", Some(5432), "service"),
        ],
        None,
    );
    let fleet = merge_test(
        spec(
            apps(&[
                ("go-hello", None, "web"),
                ("local-db", Some(5432), "service"),
            ]),
            vec![project("prospectus", 256, 3)],
            vec![],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 4);
    assert_eq!(fleet.stale, Vec::new());
    assert_eq!(fleet.errors, Vec::<String>::new());
}

#[test]
fn corrupt_cache_keeps_local_apps_running() {
    let root = home("corrupt");
    cached(&root, "prospectus", &[], Some("apps: ["));
    let fleet = merge_test(
        spec(
            apps(&[("go-hello", None, "web")]),
            vec![project("prospectus", 128, 3)],
            vec![],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 1);
    assert_eq!(fleet.stale.len(), 1);
    assert_eq!(fleet.stale[0].project, Name::new("prospectus").unwrap());
    assert!(fleet.errors[0].starts_with("prospectus:"));
}

#[test]
fn project_quota_is_enforced_per_project() {
    let root = home("quota");
    cached(
        &root,
        "prospectus",
        &[
            ("prospectus-web", None, "web"),
            ("prospectus-db", Some(5432), "service"),
        ],
        None,
    );
    let fleet = merge_test(
        spec(
            apps(&[("go-hello", None, "web")]),
            vec![project("prospectus", 128, 1)],
            vec![],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 1);
    assert_eq!(fleet.stale.len(), 1);
    assert!(fleet.errors[0].contains("more than 1 components"));
}

#[test]
fn name_clash_skips_only_the_project() {
    let root = home("clash");
    cached(
        &root,
        "prospectus",
        &[("prospectus-web", None, "web")],
        None,
    );
    let fleet = merge_test(
        spec(
            apps(&[("prospectus-web", None, "web")]),
            vec![project("prospectus", 256, 3)],
            vec![],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 1);
    assert_eq!(fleet.apps[0].name, Name::new("prospectus-web").unwrap());
    assert_eq!(
        fleet.origins[&Name::new("prospectus-web").unwrap()],
        Origin::Local
    );
    assert_eq!(fleet.stale.len(), 1);
    assert!(fleet.errors[0].contains("already in the fleet"));
}

#[test]
fn missing_cache_reports_not_synced() {
    let root = home("pending");
    let fleet = merge_test(
        spec(vec![], vec![project("prospectus", 128, 3)], vec![]),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.apps.len(), 0);
    assert_eq!(fleet.stale.len(), 1);
    assert_eq!(fleet.errors, vec!["prospectus: not synced yet".to_string()]);
}

#[test]
fn route_without_an_app_is_dropped() {
    let root = home("route");
    let fleet = merge_test(
        spec(
            apps(&[("go-hello", None, "web")]),
            vec![project("prospectus", 128, 3)],
            vec![route("go-hello", None), route("prospectus-web", None)],
        ),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("merge");

    assert_eq!(fleet.routes.len(), 1);
    assert_eq!(fleet.routes[0].name, Name::new("go-hello").unwrap());
    assert!(fleet
        .errors
        .iter()
        .any(|error| error == "prospectus-web: route names no app"));
}

#[test]
fn local_pool_excludes_reserved_quota() {
    let root = home("pool");
    let reserved = platform_domain::QuotaDefaults { mib: 256, apps: 4 };
    let fits = merge_test(
        spec(vec![], vec![project("prospectus", 256, 4)], vec![]),
        &Cache::new(root.clone()),
        limits(24, 768),
        reserved,
    )
    .expect("merge");
    assert!(fits.errors[0].contains("not synced yet"));

    let over = merge_test(
        spec(vec![], vec![project("prospectus", 400, 30)], vec![]),
        &Cache::new(root),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    );
    assert!(matches!(
        over,
        Err(MergeError::Project { ref message, .. }) if message.contains("local app slots")
    ));
}

#[test]
fn local_only_validates_against_the_reduced_pool() {
    let fleet = local_only(
        spec(
            apps(&[("go-hello", None, "web")]),
            vec![],
            vec![route("go-hello", None)],
        ),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    )
    .expect("local fleet");
    assert_eq!(fleet.apps.len(), 1);
    assert_eq!(fleet.routes.len(), 1);
    assert_eq!(fleet.revisions.len(), 0);

    let too_big = local_only(
        spec(vec![], vec![project("prospectus", 2000, 4)], vec![]),
        limits(24, 1536),
        platform_domain::QuotaDefaults::default(),
    );
    assert!(matches!(too_big, Err(MergeError::Project { .. })));
}
