use platform_domain::{App, Kind};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(deployment: Option<&str>) -> App {
    let yaml = format!(
        "name: shop-db\nkind: service\nprofile: generic\nmem: 128MiB\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 5432\nhealth: tcp\n{}",
        deployment
            .map_or_default(|name| format!("deployment: {name}\n"))
    );
    let mut app: App = serde_yaml::from_str(&yaml).expect("app");
    app.kind = Kind::Service;
    app
}

#[test]
fn a_service_is_not_tied_to_the_deployment_target() {
    let unit = platformd::runtime::units::render(&app(Some("shop")), "c").container;
    assert!(
        !unit.contains("PartOf=deployment-shop.target"),
        "stopping a sleeping service must not tear down its deployment:\n{unit}"
    );
    assert!(
        unit.contains("StartLimitIntervalSec=0"),
        "a service must be able to wake repeatedly:\n{unit}"
    );
}

#[test]
fn an_ungrouped_workload_has_no_partof() {
    let unit = platformd::runtime::units::render(&app(None), "c").container;
    assert!(!unit.contains("PartOf"), "{unit}");
}

#[test]
fn the_target_does_not_require_sleepable_services() {
    let db = app(Some("shop"));
    let members = vec![&db];
    let unit = platformd::runtime::units::deployment_target("c", "shop", &members);
    assert!(!unit.contains("Requires=app-shop-db.service"));
    assert!(!unit.contains("After=app-shop-db.service"));
    assert!(unit.contains("Description=Deployment shop"));
}

fn web_app(deployment: Option<&str>) -> App {
    let yaml = format!(
        "name: shop-web\nkind: web\nprofile: generic\nmem: 128MiB\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 8101\n{}",
        deployment
            .map_or_default(|name| format!("deployment: {name}\n"))
    );
    serde_yaml::from_str(&yaml).expect("app")
}

#[test]
fn the_target_leaves_sleeping_members_to_the_socket() {
    let db = app(Some("shop"));
    let web = web_app(Some("shop"));
    let members = vec![&db, &web];
    let unit = platformd::runtime::units::deployment_target("c", "shop", &members);
    assert!(
        !unit.contains("app-shop-web"),
        "a web member started by the target gets a bridge without a socket fd:\n{unit}"
    );
    assert!(
        !unit.contains("Requires=app-shop-db.service"),
        "a target start must not wake a sleeping service: {unit}"
    );
}
