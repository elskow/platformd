use platform_domain::{assign_deployment, parse, removal_blocker, App, Name, RemovalBlocker};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(name: &str, kind: &str, port: Option<u16>, links: &str) -> App {
    let port_line = port.map_or_else(String::new, |p| format!("port: {p}\n"));
    let yaml = format!(
        "name: {name}\nkind: {kind}\nimage: ghcr.io/x/a@sha256:{DIGEST}\n{port_line}{links}"
    );
    serde_yaml::from_str(&yaml).expect("fixture app")
}

#[test]
fn the_last_workload_cannot_be_removed() {
    let apps = [app("solo", "web", None, "")];
    let target = Name::new("solo").expect("valid");
    assert_eq!(
        removal_blocker(&apps, &target),
        Err(RemovalBlocker::LastWorkload)
    );
}

#[test]
fn the_last_workload_rule_only_matches_the_target() {
    let apps = [app("solo", "web", None, "")];
    let target = Name::new("other").expect("valid");
    assert_eq!(removal_blocker(&apps, &target), Ok(()));
}

#[test]
fn a_linked_target_names_each_dependent() {
    let apps = [
        app("shop-web", "web", None, "links: [shop-db]"),
        app("shop-db", "service", Some(5432), ""),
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
        app("shop-web", "web", None, ""),
        app("shop-db", "service", Some(5432), ""),
    ];
    let target = Name::new("shop-web").expect("valid");
    assert_eq!(removal_blocker(&apps, &target), Ok(()));
}

#[test]
fn grouping_assigns_only_the_selected_apps() {
    let mut apps = [
        app("shop-web", "web", None, ""),
        app("shop-db", "service", Some(5432), "deployment: legacy"),
        app("loose", "web", None, ""),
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
    let raw = format!("apps:\n  - name: solo\n    image: ghcr.io/x/a@sha256:{DIGEST}\n");
    let apps = parse(&raw).expect("fixture spec");
    let target = Name::new("solo").expect("valid");
    assert_eq!(
        removal_blocker(&apps, &target),
        Err(RemovalBlocker::LastWorkload)
    );
}
