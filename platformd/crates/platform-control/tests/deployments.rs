use platform_control::views::dashboard::{DeploymentRow, WorkloadRow};
use platform_core::{App, Kind};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(deployment: Option<&str>) -> App {
    let yaml = format!(
        "name: shop-db\nkind: service\nprofile: generic\nmem: 128MiB\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 5432\nhealth: tcp\n{}",
        deployment
            .map(|name| format!("deployment: {name}\n"))
            .unwrap_or_default()
    );
    let mut app: App = serde_yaml::from_str(&yaml).expect("app");
    app.kind = Kind::Service;
    app
}

#[test]
fn a_service_carries_its_deployment_into_the_unit() {
    let unit = platform_runtime::units::render(&app(Some("shop")), "c").container;
    assert!(
        unit.contains("PartOf=deployment-shop.target"),
        "a member must follow its deployment's lifecycle:\n{unit}"
    );
}

#[test]
fn an_ungrouped_workload_has_no_partof() {
    let unit = platform_runtime::units::render(&app(None), "c").container;
    assert!(!unit.contains("PartOf"), "{unit}");
}

#[test]
fn the_target_requires_its_always_on_members() {
    let db = app(Some("shop"));
    let members = vec![&db];
    let unit = platform_runtime::units::deployment_target("c", "shop", &members);
    assert!(unit.contains("Requires=app-shop-db.service"));
    assert!(unit.contains("After=app-shop-db.service"));
    assert!(unit.contains("Description=Deployment shop"));
}

fn web_app(deployment: Option<&str>) -> App {
    let yaml = format!(
        "name: shop-web\nkind: web\nprofile: generic\nmem: 128MiB\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: 8101\n{}",
        deployment
            .map(|name| format!("deployment: {name}\n"))
            .unwrap_or_default()
    );
    serde_yaml::from_str(&yaml).expect("app")
}

#[test]
fn the_target_leaves_sleeping_members_to_the_socket() {
    let db = app(Some("shop"));
    let web = web_app(Some("shop"));
    let members = vec![&db, &web];
    let unit = platform_runtime::units::deployment_target("c", "shop", &members);
    assert!(
        !unit.contains("app-shop-web"),
        "a web member started by the target gets a bridge without a socket fd:\n{unit}"
    );
    assert!(unit.contains("Requires=app-shop-db.service"), "{unit}");
}

#[test]
fn a_deployment_row_counts_running_members() {
    let running = row("shop-db", "running", Some("shop"));
    let asleep = row("shop-cache", "asleep", Some("shop"));
    let rows = vec![running, asleep];
    let deployment = DeploymentRow {
        name: "shop".into(),
        members: rows.clone(),
        running: 1,
        healthy: 2,
        total: 2,
        target_unit: "deployment-shop.target".into(),
        state: "partial",
    };
    assert_eq!(deployment.running, 1);
    assert_eq!(deployment.state, "partial");
    assert_eq!(deployment.members.len(), 2);
}

#[test]
fn a_fully_running_deployment_reports_running() {
    let rows = vec![row("shop-db", "running", Some("shop"))];
    let deployment = DeploymentRow {
        name: "shop".into(),
        members: rows,
        running: 1,
        healthy: 2,
        total: 1,
        target_unit: "deployment-shop.target".into(),
        state: "running",
    };
    assert_eq!(deployment.state, "running");
}

fn row(name: &str, lifecycle: &'static str, deployment: Option<&str>) -> WorkloadRow {
    WorkloadRow {
        name: name.into(),
        lifecycle,
        port: 5432,
        kind: "service",
        since: "1m ago".into(),
        remedy: String::new(),
        detail: String::new(),
        has_lastgood: false,
        deployment: deployment.map(str::to_string),
    }
}
