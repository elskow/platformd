use platform_domain::App;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(yaml: &str) -> App {
    serde_yaml::from_str(yaml).expect("app")
}

fn web() -> App {
    app(&format!(
        "name: web-app\nkind: web\nprofile: go\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 8101\n"
    ))
}

fn service() -> App {
    app(&format!(
        "name: db-1\nkind: service\nprofile: go\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 5432\nhealth: tcp\n"
    ))
}

fn job() -> App {
    app(&format!(
        "name: migrate\nkind: job\nprofile: go\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 8080\nhealth: none\n"
    ))
}

#[test]
fn only_web_renders_a_socket_and_bridge() {
    assert!(platformd::runtime::units::render(&web(), "c")
        .socket
        .is_some());
    assert!(platformd::runtime::units::render(&web(), "c")
        .bridge
        .is_some());
    assert!(platformd::runtime::units::render(&service(), "c")
        .socket
        .is_none());
    assert!(platformd::runtime::units::render(&service(), "c")
        .bridge
        .is_none());
    assert!(platformd::runtime::units::render(&job(), "c")
        .socket
        .is_none());
}

#[test]
fn web_publishes_to_the_host_but_services_do_not() {
    let web_unit = platformd::runtime::units::render(&web(), "c").container;
    assert!(web_unit.contains("PublishPort=127.0.0.1:9101:9101"));
    let service_unit = platformd::runtime::units::render(&service(), "c").container;
    assert!(
        !service_unit.contains("PublishPort"),
        "internal services need no host port:\n{service_unit}"
    );
}

#[test]
fn a_service_joins_the_shared_network_with_its_name_as_alias() {
    let unit = platformd::runtime::units::render(&service(), "c").container;
    assert!(unit.contains("Requires=app-network-network.service"));
    assert!(unit.contains("After=app-network-network.service"));
    assert!(unit.contains("Network=app-network"));
    assert!(unit.contains("NetworkAlias=db-1"));
}

#[test]
fn a_web_workload_also_joins_the_network() {
    let unit = platformd::runtime::units::render(&web(), "c").container;
    assert!(unit.contains("After=app-network-network.service"));
    assert!(unit.contains("Network=app-network"));
}

#[test]
fn a_job_never_restarts() {
    let unit = platformd::runtime::units::render(&job(), "c").container;
    assert!(unit.contains("Restart=no"), "{unit}");
}

#[test]
fn a_service_restarts_on_failure() {
    let unit = platformd::runtime::units::render(&service(), "c").container;
    assert!(unit.contains("Restart=on-failure"), "{unit}");
}

#[test]
fn a_service_starts_when_installed_rather_than_waiting_for_traffic() {
    let mut app = service();
    app.kind = platform_domain::Kind::Service;
    assert!(!app.kind.socket_activated());
}

#[test]
fn a_link_becomes_a_host_environment_variable() {
    let mut app = web();
    app.links = vec![platform_domain::Name::new("db-1").unwrap()];
    let unit = platformd::runtime::units::render(&app, "c").container;
    assert!(unit.contains(r#"Environment="DB_1_HOST=db-1""#), "{unit}");
}

#[test]
fn a_service_targeting_port_5432_keeps_the_port() {
    let app = service();
    assert_eq!(app.port.container(), 5432);
}

#[test]
fn the_network_unit_declares_the_shared_bridge() {
    let unit = platformd::runtime::units::network_unit("c");
    assert!(unit.contains("NetworkName=app-network"));
    assert!(unit.contains("Driver=bridge"));
}
