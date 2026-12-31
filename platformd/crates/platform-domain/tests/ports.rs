use platform_domain::port::{PortConflict, Ports};
use platform_domain::{App, Name, Port};
use std::collections::BTreeMap;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(name: &str, kind: &str, port: Option<u16>) -> App {
    let port_line = port.map_or_else(String::new, |p| format!("port: {p}\n"));
    let yaml =
        format!("name: {name}\nkind: {kind}\nimage: ghcr.io/x/a@sha256:{DIGEST}\n{port_line}");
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
fn a_new_web_app_is_assigned_an_internal_slot() {
    let mut ports = table(&[]);
    let entries = ports
        .assign(&[app("go-hello", "web", None)])
        .expect("slot assigned");
    assert_eq!(
        entries,
        vec![(
            Name::new("go-hello").expect("valid"),
            Port::new(8100).expect("managed")
        )]
    );
    assert_eq!(
        ports.recorded(&Name::new("go-hello").unwrap()),
        Some(Port::new(8100).unwrap())
    );
}

#[test]
fn an_already_recorded_port_is_stable() {
    let mut ports = table(&[("go-hello", 8101)]);
    let entries = ports
        .assign(&[app("go-hello", "web", Some(3000))])
        .expect("no conflict");
    assert_eq!(entries, Vec::new());
    assert_eq!(
        ports.recorded(&Name::new("go-hello").unwrap()),
        Some(Port::new(8101).unwrap())
    );
}

#[test]
fn assign_skips_used_slots_and_persists_new_ones() {
    let mut ports = table(&[("go-hello", 8100), ("py-web", 8101)]);
    let entries = ports
        .assign(&[
            app("go-hello", "web", None),
            app("py-web", "web", None),
            app("rust-web", "web", Some(4000)),
        ])
        .expect("assigned");
    assert_eq!(
        entries,
        vec![(
            Name::new("rust-web").expect("valid"),
            Port::new(8102).expect("managed")
        )]
    );
}

#[test]
fn preview_assign_does_not_mutate_the_ledger() {
    let ports = table(&[("go-hello", 8100)]);
    let preview = ports
        .preview_assign(&[app("new-web", "web", None)])
        .expect("preview");
    assert_eq!(
        preview.recorded(&Name::new("new-web").unwrap()),
        Some(Port::new(8101).unwrap())
    );
    assert_eq!(ports.recorded(&Name::new("new-web").unwrap()), None);
}

#[test]
fn services_and_jobs_stay_out_of_the_ledger() {
    let mut ports = table(&[]);
    let entries = ports
        .assign(&[
            app("shop-db", "service", Some(5432)),
            app("nightly", "job", None),
        ])
        .expect("no conflict");
    assert_eq!(entries, Vec::new());
}

#[test]
fn pool_exhaustion_is_reported() {
    let full: BTreeMap<Name, Port> = (8100..=8199)
        .map(|slot| {
            (
                Name::new(format!("app-{slot}")).unwrap(),
                Port::new(slot).unwrap(),
            )
        })
        .collect();
    let mut ports: Ports = full.into();
    let err = ports
        .assign(&[app("overflow", "web", None)])
        .expect_err("pool full");
    assert_eq!(err, PortConflict::PoolExhausted);
}
