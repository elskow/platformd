use platformd::runtime::config::Config;
use std::path::{Path, PathBuf};

fn home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platformd-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp home");
    dir
}

fn apps_yaml() -> String {
    let digest = "ab".repeat(32);
    format!(
        "apps:\n\
        \x20 - name: e2e-web\n\
        \x20   profile: generic\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 8101\n\
        \x20 - name: e2e-db\n\
        \x20   kind: service\n\
        \x20   health: tcp\n\
        \x20   profile: generic\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 5432\n"
    )
}

fn adopt(home: &Path) -> Option<i32> {
    platformd::cli::run(&["routes".into(), "adopt".into()], &Config::default(), home)
}

fn check(home: &Path) -> Option<i32> {
    platformd::cli::run(
        &["routes".into(), "adopt".into(), "--check".into()],
        &Config::default(),
        home,
    )
}

fn fleet(home: &Path) -> platform_domain::FleetSpec {
    let raw = std::fs::read_to_string(home.join("apps.yaml")).expect("apps.yaml");
    platform_domain::parse_fleet(&raw).expect("the adopted file parses")
}

#[test]
fn adopt_adds_one_route_per_routed_app() {
    let home = home("adopt");
    std::fs::write(home.join("apps.yaml"), apps_yaml()).expect("write apps.yaml");

    assert_eq!(adopt(&home), Some(0));
    let adopted = fleet(&home);
    assert_eq!(
        adopted
            .routes
            .iter()
            .map(|route| route.name.as_str())
            .collect::<Vec<_>>(),
        vec!["e2e-web"],
        "a service app must not be adopted"
    );
    assert!(adopted.routes.iter().all(|route| route.host.is_none()));
    assert_eq!(adopted.apps.len(), 2, "the apps are preserved");
}

#[test]
fn adopt_is_idempotent() {
    let home = home("idempotent");
    std::fs::write(home.join("apps.yaml"), apps_yaml()).expect("write apps.yaml");

    assert_eq!(adopt(&home), Some(0));
    let first = std::fs::read_to_string(home.join("apps.yaml")).expect("apps.yaml");
    assert_eq!(adopt(&home), Some(0));
    let second = std::fs::read_to_string(home.join("apps.yaml")).expect("apps.yaml");
    assert_eq!(first, second, "a second run must change nothing");
}

#[test]
fn check_reports_missing_routes_without_writing() {
    let home = home("check");
    std::fs::write(home.join("apps.yaml"), apps_yaml()).expect("write apps.yaml");
    let before = std::fs::read_to_string(home.join("apps.yaml")).expect("apps.yaml");

    assert_eq!(check(&home), Some(1));
    assert_eq!(
        std::fs::read_to_string(home.join("apps.yaml")).expect("apps.yaml"),
        before,
        "--check must not write"
    );

    assert_eq!(adopt(&home), Some(0));
    assert_eq!(check(&home), Some(0));
}

#[test]
fn an_unparseable_spec_fails() {
    let home = home("broken");
    std::fs::write(home.join("apps.yaml"), "apps: [").expect("write apps.yaml");
    assert_eq!(adopt(&home), Some(1));
}
