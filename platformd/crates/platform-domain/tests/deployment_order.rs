//! Start/stop ordering comes from `links`: a provider must come up before the
//! component that links to it, and go down after it.

use platform_domain::deployment::{start_order, stop_order};
use platform_domain::{parse, App};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn load(blocks: &[String]) -> Vec<App> {
    let mut yaml = String::from("apps:\n");
    for block in blocks {
        yaml.push_str(block);
    }
    parse(&yaml).expect("fixture: the generated spec parses")
}

fn service(name: &str, port: u16, links: &[&str]) -> String {
    let links = if links.is_empty() {
        String::new()
    } else {
        format!("    links: [{}]\n", links.join(", "))
    };
    format!(
        "  - name: {name}\n    kind: service\n    health: tcp\n    profile: generic\n\
         \x20   image: example.com/a:1@sha256:{DIGEST}\n    port: {port}\n    deployment: store\n{links}"
    )
}

fn web(name: &str, port: u16, links: &[&str]) -> String {
    format!(
        "  - name: {name}\n    profile: generic\n    image: example.com/a:1@sha256:{DIGEST}\n\
         \x20   port: {port}\n    deployment: store\n    links: [{}]\n",
        links.join(", ")
    )
}

fn names(apps: &[&App]) -> Vec<String> {
    apps.iter().map(|app| app.name.to_string()).collect()
}

#[test]
fn a_provider_starts_before_its_dependent() {
    let apps = load(&[
        web("store-web", 8101, &["store-db"]),
        service("store-db", 5432, &[]),
    ]);
    let order = names(&start_order(&apps.iter().collect::<Vec<_>>()));
    assert_eq!(order, vec!["store-db", "store-web"], "db first, app second");
}

#[test]
fn stopping_reverses_it_app_first_then_the_database() {
    let apps = load(&[
        web("store-web", 8101, &["store-db"]),
        service("store-db", 5432, &[]),
    ]);
    let order = names(&stop_order(&apps.iter().collect::<Vec<_>>()));
    assert_eq!(
        order,
        vec!["store-web", "store-db"],
        "the app must stop before the database it depends on"
    );
}

#[test]
fn two_providers_are_ordered_and_the_dependent_comes_last() {
    let apps = load(&[
        web("store-web", 8101, &["store-db", "store-cache"]),
        service("store-db", 5432, &[]),
        service("store-cache", 6379, &[]),
    ]);
    let order = names(&start_order(&apps.iter().collect::<Vec<_>>()));
    assert_eq!(order.len(), 3);
    assert_eq!(order[2], "store-web", "the dependent is last: {order:?}");
    let stop = names(&stop_order(&apps.iter().collect::<Vec<_>>()));
    assert_eq!(stop[0], "store-web", "the dependent stops first: {stop:?}");
}

#[test]
fn independent_members_keep_the_spec_order() {
    let apps = load(&[
        service("store-db", 5432, &[]),
        service("store-cache", 6379, &[]),
    ]);
    let order = names(&start_order(&apps.iter().collect::<Vec<_>>()));
    assert_eq!(order, vec!["store-db", "store-cache"], "deterministic");
}
