//! Rendering tests only: rows group by deployment and carry the badge that
//! `workloads` computed. The rules themselves (what is healthy, what state a
//! deployment reads as) live in `platform-runtime`'s health tests; these tests
//! prove the wiring passes them through untouched.

use platform_control::views::dashboard::{deployment_rows, WorkloadRow};
use platform_core::Kind;
use platform_runtime::workloads::{deployments as compute, DeploymentStatus, Lifecycle};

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

fn statuses(members: &[(&str, Lifecycle, Kind)]) -> Vec<DeploymentStatus> {
    compute(
        members
            .iter()
            .map(|(deployment, lifecycle, kind)| (deployment.to_string(), *lifecycle, *kind)),
    )
}

#[test]
fn workloads_sharing_a_deployment_become_one_row() {
    let rows = vec![
        row("shop-db", "running", Some("shop")),
        row("shop-cache", "running", Some("shop")),
        row("loose-web", "running", None),
    ];
    let computed = statuses(&[
        ("shop", Lifecycle::Running, Kind::Service),
        ("shop", Lifecycle::Running, Kind::Service),
    ]);
    let deployments = deployment_rows(&rows, &computed);
    assert_eq!(
        deployments.len(),
        1,
        "an ungrouped workload is not a deployment"
    );
    assert_eq!(deployments[0].name, "shop");
    assert_eq!(deployments[0].total, 2);
    assert_eq!(
        deployments[0].members.len(),
        2,
        "the card keeps the member rows for display"
    );
}

#[test]
fn the_badge_comes_from_the_computed_status() {
    let rows = vec![
        row("shop-db", "running", Some("shop")),
        row("shop-cache", "stopped", Some("shop")),
    ];
    let computed = statuses(&[
        ("shop", Lifecycle::Running, Kind::Service),
        ("shop", Lifecycle::Failed, Kind::Service),
    ]);
    let deployments = deployment_rows(&rows, &computed);
    assert_eq!(deployments[0].state, "partial");
    assert_eq!(deployments[0].healthy, 1);
}

#[test]
fn a_fully_stopped_deployment_reads_as_stopped() {
    let rows = vec![
        row("shop-db", "stopped", Some("shop")),
        row("shop-web", "asleep", Some("shop")),
    ];
    let computed = statuses(&[
        ("shop", Lifecycle::Stopped, Kind::Service),
        ("shop", Lifecycle::Asleep, Kind::Web),
    ]);
    let deployments = deployment_rows(&rows, &computed);
    assert_eq!(deployments[0].state, "stopped");
    assert_eq!(
        deployments[0].healthy, 0,
        "the count must agree with the badge: a disarmed socket is not up"
    );
}

#[test]
fn a_deployment_row_points_at_its_target_unit() {
    let rows = vec![row("shop-db", "running", Some("shop"))];
    let computed = statuses(&[("shop", Lifecycle::Running, Kind::Service)]);
    let deployments = deployment_rows(&rows, &computed);
    assert_eq!(deployments[0].target_unit, "deployment-shop.target");
}
