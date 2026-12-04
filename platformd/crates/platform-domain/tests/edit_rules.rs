use platform_domain::{
    assign_deployment, parse, removal_blocker, retains_port, App, DeclaredPort, Name,
    RemovalBlocker,
};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(name: &str, kind: &str, port: u16, links: &str) -> App {
    let yaml = format!(
        "name: {name}\nkind: {kind}\nprofile: generic\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: {port}\n{links}"
    );
    serde_yaml::from_str(&yaml).expect("fixture app")
}

#[test]
fn the_last_workload_cannot_be_removed() {
    let apps = [app("solo", "web", 8101, "")];
    let target = Name::new("solo").expect("valid");
    assert_eq!(
        removal_blocker(&apps, &target),
        Err(RemovalBlocker::LastWorkload)
    );
}

#[test]
fn the_last_workload_rule_only_matches_the_target() {
    let apps = [app("solo", "web", 8101, "")];
    let target = Name::new("other").expect("valid");
    assert_eq!(removal_blocker(&apps, &target), Ok(()));
}

#[test]
fn a_linked_target_names_each_dependent() {
    let apps = [
        app("shop-web", "web", 8101, "links: [shop-db]"),
        app("shop-db", "service", 5432, ""),
    ];
    let target = Name::new("shop-db").expect("valid");
    assert_eq!(
        removal_blocker(&apps, &target),
        Err(RemovalBlocker::LinkedBy(vec![
            Name::new("shop-web").expect("valid")
        ]))
    );
}

#[test]
fn an_unlinked_workload_can_be_removed() {
    let apps = [
        app("shop-web", "web", 8101, ""),
        app("shop-db", "service", 5432, ""),
    ];
    let target = Name::new("shop-web").expect("valid");
    assert_eq!(removal_blocker(&apps, &target), Ok(()));
}

#[test]
fn a_created_app_keeps_its_port() {
    let existing = app("shop-web", "web", 8101, "");
    assert!(retains_port(
        &existing,
        &DeclaredPort::new(8101).expect("managed port")
    ));
    assert!(!retains_port(
        &existing,
        &DeclaredPort::new(8102).expect("managed port")
    ));
}

#[test]
fn grouping_assigns_only_the_selected_apps() {
    let mut apps = [
        app("shop-web", "web", 8101, ""),
        app("shop-db", "service", 5432, "deployment: legacy"),
        app("loose", "web", 8102, ""),
    ];
    let names = [
        Name::new("shop-web").expect("valid"),
        Name::new("shop-db").expect("valid"),
    ];
    let target = Name::new("shop").expect("valid");
    assign_deployment(&mut apps, &names, &target);
    assert_eq!(apps[0].deployment_name(), Some("shop"));
    assert_eq!(apps[1].deployment_name(), Some("shop"));
    assert_eq!(apps[2].deployment_name(), None);
}

#[test]
fn a_parsed_spec_feeds_the_rules() {
    let raw = format!(
        "apps:\n  - name: solo\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8101\n"
    );
    let apps = parse(&raw).expect("fixture spec");
    let target = Name::new("solo").expect("valid");
    assert_eq!(
        removal_blocker(&apps, &target),
        Err(RemovalBlocker::LastWorkload)
    );
}
