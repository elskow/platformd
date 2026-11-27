use platform_core::{validate, Kind, Violation};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(apps: &str) -> String {
    format!("apps:\n{apps}")
}

fn parse(raw: &str) -> Result<Vec<platform_core::App>, Violation> {
    let apps = platform_core::parse(raw).expect("yaml");
    validate(apps)
}

fn web(name: &str, port: u16, links: &str) -> String {
    format!(
        "  - name: {name}\n    kind: web\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {port}\n{links}"
    )
}

fn service(name: &str, port: u16, health: &str, links: &str) -> String {
    format!(
        "  - name: {name}\n    kind: service\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {port}\n    health: {health}\n{links}"
    )
}

#[test]
fn a_web_workload_defaults_to_http_health_and_a_managed_port() {
    let apps = parse(&yaml(&web("web-app", 8101, ""))).expect("valid");
    assert_eq!(apps[0].kind, Kind::Web);
    assert!(apps[0].port.managed().is_some());
    assert!(apps[0].exposes_route());
}

#[test]
fn a_service_declares_its_own_real_port() {
    let apps = parse(&yaml(&service("db-1", 5432, "tcp", ""))).expect("valid");
    assert_eq!(apps[0].kind, Kind::Service);
    assert_eq!(apps[0].port.container(), 5432);
    assert!(!apps[0].exposes_route());
    assert!(apps[0].port.managed().is_none());
}

#[test]
fn a_web_workload_cannot_use_a_native_port() {
    let error = parse(&yaml(&web("web-app", 5432, ""))).expect_err("must reject");
    assert!(
        matches!(error, Violation::PortKindMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_service_cannot_use_a_managed_port() {
    let error = parse(&yaml(&service("db-1", 8101, "tcp", ""))).expect_err("must reject");
    assert!(
        matches!(error, Violation::PortKindMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_service_cannot_use_an_http_health_path() {
    let error = parse(&yaml(&service("db-1", 5432, "http", ""))).expect_err("must reject");
    assert!(
        matches!(error, Violation::HealthKindMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_job_needs_no_health_check() {
    let job = format!(
        "  - name: migrate\n    kind: job\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8080\n    health: none\n"
    );
    let apps = parse(&yaml(&job)).expect("valid");
    assert_eq!(apps[0].kind, Kind::Job);
    assert!(apps[0].port.managed().is_none());
}

#[test]
fn a_link_to_a_declared_workload_is_accepted() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", 8101, "    links: [db-1]"),
        service("db-1", 5432, "tcp", "")
    )))
    .expect("valid");
    assert_eq!(apps[0].links[0].as_str(), "db-1");
}

#[test]
fn a_link_to_a_missing_workload_is_rejected() {
    let error = parse(&yaml(&web("web-app", 8101, "    links: [nope]"))).expect_err("must reject");
    assert!(matches!(error, Violation::UnresolvedLink { .. }), "{error}");
}

#[test]
fn a_self_link_is_rejected() {
    let error =
        parse(&yaml(&web("web-app", 8101, "    links: [web-app]"))).expect_err("must reject");
    assert!(matches!(error, Violation::SelfLink { .. }), "{error}");
}

#[test]
fn link_env_names_the_host_and_port_key() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", 8101, "    links: [db-1]"),
        service("db-1", 5432, "tcp", "")
    )))
    .expect("valid");
    let env = apps[0].link_env();
    assert_eq!(env.get("DB_1"), Some(&"db-1".to_string()));
}

#[test]
fn a_hyphenated_link_becomes_an_underscored_key() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", 8101, "    links: [msg-broker]"),
        service("msg-broker", 5672, "tcp", "")
    )))
    .expect("valid");
    assert!(apps[0].link_env().contains_key("MSG_BROKER"));
}

#[test]
fn a_workload_without_an_env_file_is_ready() {
    use platform_core::{EnvFiles, Readiness};
    let apps = parse(&yaml(&web("web-app", 8101, ""))).expect("valid");
    let env = EnvFiles::at(std::env::temp_dir());
    assert!(
        matches!(env.inspect(&apps[0]), Readiness::Ready),
        "an app that declares no env_file must not be held back"
    );
}

#[test]
fn a_declared_env_file_still_gates_readiness() {
    use platform_core::{EnvFiles, Readiness};
    let spec = format!(
        "  - name: web-app\n    kind: web\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8101\n    env_file: web-app.env\n"
    );
    let apps = parse(&yaml(&spec)).expect("valid");
    let env = EnvFiles::at(std::env::temp_dir().join("definitely-missing"));
    assert!(matches!(
        env.inspect(&apps[0]),
        Readiness::MissingEnvFile { .. }
    ));
}
