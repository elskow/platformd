use platform_domain::deployment::groups;
use platform_domain::{validate_with, Limits, Violation};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(apps: &str) -> String {
    format!("apps:\n{apps}")
}

fn service(name: &str, port: u16, links: &str) -> String {
    format!(
        "  - name: {name}\n    kind: service\n    profile: generic\n    mem: 128MiB\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {port}\n    health: tcp\n{links}"
    )
}

fn web(name: &str, port: u16, links: &str) -> String {
    format!(
        "  - name: {name}\n    kind: web\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {port}\n{links}"
    )
}

fn parse(raw: &str) -> Result<Vec<platform_domain::App>, Violation> {
    validate_with(
        platform_domain::parse(raw).expect("yaml"),
        Limits::default(),
    )
}

#[test]
fn a_workload_can_declare_its_deployment() {
    let spec = service("shop-db", 5432, "    deployment: shop\n");
    let apps = parse(&yaml(&spec)).expect("valid");
    assert_eq!(apps[0].deployment_name(), Some("shop"));
}

#[test]
fn grouped_workloads_appear_as_one_deployment() {
    let spec = format!(
        "{}\n{}",
        service("shop-db", 5432, "    deployment: shop\n"),
        service("shop-cache", 6379, "    deployment: shop\n")
    );
    let apps = parse(&yaml(&spec)).expect("valid");
    let grouped = groups(&apps);
    assert_eq!(grouped.len(), 1);
    assert_eq!(grouped["shop"].len(), 2);
}

#[test]
fn a_link_inside_the_same_deployment_is_accepted() {
    let spec = format!(
        "{}\n{}",
        web(
            "shop-web",
            8101,
            "    deployment: shop\n    links: [shop-db]\n"
        ),
        service("shop-db", 5432, "    deployment: shop\n")
    );
    parse(&yaml(&spec)).expect("same-deployment links are the point");
}

#[test]
fn a_link_across_deployments_is_rejected() {
    let spec = format!(
        "{}\n{}",
        web(
            "shop-web",
            8101,
            "    deployment: shop\n    links: [other-db]\n"
        ),
        service("other-db", 5432, "    deployment: other\n")
    );
    let error = parse(&yaml(&spec)).expect_err("deployments must not reach into each other");
    assert!(
        matches!(error, Violation::CrossDeploymentLink { .. }),
        "{error}"
    );
}

#[test]
fn an_ungrouped_workload_linking_into_a_deployment_is_rejected() {
    let spec = format!(
        "{}\n{}",
        web("loose-web", 8101, "    links: [shop-db]\n"),
        service("shop-db", 5432, "    deployment: shop\n")
    );
    let error = parse(&yaml(&spec)).expect_err("no group means no cross-links");
    assert!(
        matches!(error, Violation::CrossDeploymentLink { .. }),
        "{error}"
    );
}

#[test]
fn workloads_without_a_deployment_keep_working() {
    let spec = format!(
        "{}\n{}",
        web("plain-web", 8101, "    links: [plain-db]\n"),
        service("plain-db", 5432, "")
    );
    parse(&yaml(&spec)).expect("ungrouped workloads behave as before");
    let apps = platform_domain::parse(&yaml(&spec)).expect("yaml");
    assert!(groups(&apps).is_empty());
}
