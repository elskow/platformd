use platformd::views::dashboard::{deployment_rows, WorkloadRow};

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

#[test]
fn workloads_sharing_a_deployment_become_one_row() {
    let rows = vec![
        row("shop-db", "running", Some("shop")),
        row("shop-cache", "running", Some("shop")),
        row("loose-web", "running", None),
    ];
    let deployments = deployment_rows(&rows);
    assert_eq!(
        deployments.len(),
        1,
        "an ungrouped workload is not a deployment"
    );
    assert_eq!(deployments[0].name, "shop");
    assert_eq!(deployments[0].total, 2);
}

#[test]
fn a_service_asleep_is_not_healthy() {
    let rows = vec![
        row("shop-db", "running", Some("shop")),
        row("shop-cache", "asleep", Some("shop")),
    ];
    let deployments = deployment_rows(&rows);
    assert_eq!(
        deployments[0].state, "partial",
        "a sleeping service is a fault; only web workloads sleep by design"
    );
}

#[test]
fn a_web_workload_asleep_is_still_healthy() {
    let mut web = row("shop-web", "asleep", Some("shop"));
    web.kind = "web";
    let rows = vec![row("shop-db", "running", Some("shop")), web];
    let deployments = deployment_rows(&rows);
    assert_eq!(
        deployments[0].state, "running",
        "scale-to-zero is normal for a web workload"
    );
}

#[test]
fn a_stopped_deployment_says_stopped() {
    let rows = vec![
        row("shop-db", "asleep", Some("shop")),
        row("shop-cache", "asleep", Some("shop")),
    ];
    let deployments = deployment_rows(&rows);
    assert_eq!(deployments[0].state, "stopped");
}

#[test]
fn a_deployment_row_points_at_its_target_unit() {
    let rows = vec![row("shop-db", "running", Some("shop"))];
    let deployments = deployment_rows(&rows);
    assert_eq!(deployments[0].target_unit, "deployment-shop.target");
}

#[test]
fn a_fully_stopped_deployment_reads_as_stopped() {
    let rows = vec![
        row("shop-db", "stopped", Some("shop")),
        row("shop-web", "asleep", Some("shop")),
    ];
    let deployments = deployment_rows(&rows);
    assert_eq!(
        deployments[0].state, "stopped",
        "an operator stop plus an idle web workload is a stopped deployment"
    );
}

#[test]
fn a_stopped_deployment_counts_nothing_up() {
    let rows = vec![
        row("shop-db", "stopped", Some("shop")),
        row("shop-web", "asleep", Some("shop")),
    ];
    let deployments = deployment_rows(&rows);
    assert_eq!(deployments[0].state, "stopped");
    assert_eq!(
        deployments[0].healthy, 0,
        "the count must agree with the badge: a disarmed socket is not up"
    );
}
