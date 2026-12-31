use platform_domain::{validate_with, Health, Kind, Limits, Violation, DEFAULT_WEB_PORT};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(apps: &str) -> String {
    format!("apps:\n{apps}")
}

fn parse(raw: &str) -> Result<Vec<platform_domain::App>, Violation> {
    let apps = platform_domain::parse(raw).expect("yaml");
    validate_with(apps, Limits::default())
}

fn web(name: &str, port: Option<u16>, links: &str) -> String {
    let port_line = port.map_or_else(String::new, |p| format!("    port: {p}\n"));
    format!(
        "  - name: {name}\n    kind: web\n    image: ghcr.io/x/a@sha256:{DIGEST}\n{port_line}{links}"
    )
}

fn service(name: &str, port: Option<u16>, health: Option<&str>, links: &str) -> String {
    let port_line = port.map_or_else(String::new, |p| format!("    port: {p}\n"));
    let health_line = health.map_or_else(String::new, |h| format!("    health: {h}\n"));
    format!(
        "  - name: {name}\n    kind: service\n    image: ghcr.io/x/a@sha256:{DIGEST}\n{port_line}{health_line}{links}"
    )
}

#[test]
fn a_web_workload_defaults_to_http_health_and_port_8080() {
    let apps = parse(&yaml(&web("web-app", None, ""))).expect("valid");
    assert_eq!(apps[0].kind, Kind::Web);
    assert_eq!(apps[0].health, Health::Http);
    assert_eq!(apps[0].container_port(), Some(DEFAULT_WEB_PORT));
    assert!(apps[0].exposes_route());
}

#[test]
fn a_web_workload_accepts_any_valid_container_port() {
    let apps = parse(&yaml(&web("web-app", Some(3000), ""))).expect("valid");
    assert_eq!(apps[0].container_port(), Some(3000));
    assert!(apps[0].exposes_route());
}

#[test]
fn a_service_derives_tcp_health_from_port_and_none_without() {
    let with_port = parse(&yaml(&service("db-1", Some(5432), None, ""))).expect("valid");
    assert_eq!(with_port[0].kind, Kind::Service);
    assert_eq!(with_port[0].health, Health::Tcp);
    assert_eq!(with_port[0].container_port(), Some(5432));
    assert!(!with_port[0].exposes_route());

    let no_port = parse(&yaml(&service("worker", None, None, ""))).expect("valid");
    assert_eq!(no_port[0].health, Health::None);
    assert_eq!(no_port[0].container_port(), None);
}

#[test]
fn a_service_cannot_use_an_http_health_path() {
    let error =
        parse(&yaml(&service("db-1", Some(5432), Some("http"), ""))).expect_err("must reject");
    assert!(
        matches!(error, Violation::HealthKindMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_service_with_tcp_health_requires_a_port() {
    let error = parse(&yaml(&service("db-1", None, Some("tcp"), ""))).expect_err("must reject");
    assert!(
        matches!(error, Violation::TcpRequiresPort { .. }),
        "{error}"
    );
}

#[test]
fn a_job_needs_no_health_check_and_rejects_a_port() {
    let job = format!("  - name: migrate\n    kind: job\n    image: ghcr.io/x/a@sha256:{DIGEST}\n");
    let apps = parse(&yaml(&job)).expect("valid");
    assert_eq!(apps[0].kind, Kind::Job);
    assert_eq!(apps[0].health, Health::None);
    assert_eq!(apps[0].container_port(), None);

    let job_with_port = format!(
        "  - name: migrate\n    kind: job\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8080\n"
    );
    let err = parse(&yaml(&job_with_port)).expect_err("job cannot declare port");
    assert!(matches!(err, Violation::JobHasPort { .. }), "{err}");
}

#[test]
fn a_link_to_a_declared_workload_is_accepted() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", None, "    links: [db-1]"),
        service("db-1", Some(5432), None, "")
    )))
    .expect("valid");
    assert_eq!(apps[0].links[0].as_str(), "db-1");
}

#[test]
fn a_link_to_a_missing_workload_is_rejected() {
    let error = parse(&yaml(&web("web-app", None, "    links: [nope]"))).expect_err("must reject");
    assert!(matches!(error, Violation::UnresolvedLink { .. }), "{error}");
}

#[test]
fn a_self_link_is_rejected() {
    let error =
        parse(&yaml(&web("web-app", None, "    links: [web-app]"))).expect_err("must reject");
    assert!(matches!(error, Violation::SelfLink { .. }), "{error}");
}

#[test]
fn link_env_names_the_host_and_port_key() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", None, "    links: [db-1]"),
        service("db-1", Some(5432), None, "")
    )))
    .expect("valid");
    let env = apps[0].link_env();
    assert_eq!(env.get("DB_1"), Some(&"db-1".to_string()));
}

#[test]
fn a_hyphenated_link_becomes_an_underscored_key() {
    let apps = parse(&yaml(&format!(
        "{}\n{}",
        web("web-app", None, "    links: [msg-broker]"),
        service("msg-broker", Some(5672), None, "")
    )))
    .expect("valid");
    assert!(apps[0].link_env().contains_key("MSG_BROKER"));
}
