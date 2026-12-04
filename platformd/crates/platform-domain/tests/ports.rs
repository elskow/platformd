use platform_domain::port::{PortConflict, Ports};
use platform_domain::{App, Name, Port};
use std::collections::BTreeMap;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(name: &str, kind: &str, port: u16) -> App {
    let yaml = format!(
        "name: {name}\nkind: {kind}\nprofile: generic\nimage: ghcr.io/x/a@sha256:{DIGEST}\nport: {port}\n"
    );
    serde_yaml::from_str(&yaml).expect("fixture app")
}

fn table(entries: &[(&str, u16)]) -> Ports {
    let table = entries
        .iter()
        .map(|(name, port)| {
            (
                Name::new(*name).expect("valid name"),
                Port::new(*port).expect("managed port"),
            )
        })
        .collect::<BTreeMap<_, _>>();
    table.into()
}

#[test]
fn a_new_managed_port_is_claimed() {
    let entries = table(&[])
        .enforce(&[app("go-hello", "web", 8101)])
        .expect("no conflict");
    assert_eq!(
        entries,
        vec![(
            Name::new("go-hello").expect("valid"),
            Port::new(8101).expect("managed")
        )]
    );
}

#[test]
fn an_already_recorded_port_is_stable() {
    let entries = table(&[("go-hello", 8101)])
        .enforce(&[app("go-hello", "web", 8101)])
        .expect("no conflict");
    assert_eq!(entries, Vec::new());
}

#[test]
fn a_changed_port_is_reported() {
    let error = table(&[("go-hello", 8101)])
        .enforce(&[app("go-hello", "web", 8103)])
        .expect_err("ports for life");
    assert_eq!(
        error,
        PortConflict::PortChanged {
            name: Name::new("go-hello").expect("valid"),
            recorded: 8101,
            requested: 8103,
        }
    );
    assert_eq!(
        error.to_string(),
        "port for life: go-hello was assigned 8101, spec says 8103"
    );
}

#[test]
fn a_taken_port_names_the_owner() {
    let error = table(&[("go-hello", 8101)])
        .enforce(&[app("intruder", "web", 8101)])
        .expect_err("port already owned");
    assert_eq!(
        error,
        PortConflict::PortTaken {
            port: 8101,
            owner: Name::new("go-hello").expect("valid"),
        }
    );
    assert_eq!(error.to_string(), "port 8101 already belongs to go-hello");
}

#[test]
fn native_ports_stay_out_of_the_ledger() {
    let entries = table(&[])
        .enforce(&[app("shop-db", "service", 5432)])
        .expect("no conflict");
    assert_eq!(entries, Vec::new());
}

#[test]
fn the_ledger_keeps_every_name_to_port_mapping() {
    let ports = table(&[("go-hello", 8101), ("py-worker", 8102)]);
    let apps = [app("go-hello", "web", 8101), app("py-worker", "web", 8102)];
    assert_eq!(ports.enforce(&apps).expect("no conflict"), Vec::new());
}
