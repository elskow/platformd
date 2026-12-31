use platform_domain::route::{self, RouteError};
use platform_domain::{DesiredState, Host, Limits, Name, Ports, RouteSource};
use std::fmt::Write;

fn desired(names: &[&str]) -> (DesiredState, Ports) {
    let yaml = names.iter().fold("apps:\n".to_string(), |mut out, name| {
        let _ = write!(
            out,
            "  - name: {name}\n    image: ghcr.io/x/a@sha256:{}\n",
            "a".repeat(64)
        );
        out
    });
    let apps = platform_domain::parse(&yaml).expect("valid spec");
    let validated = platform_domain::validate_with(apps, Limits::default()).expect("validated");
    let mut ports = Ports::default();
    ports.assign(&validated).expect("assign slots");
    let state = DesiredState {
        apps: validated
            .into_iter()
            .map(|app| platform_domain::CheckedApp {
                app,
                readiness: platform_domain::Readiness::Ready,
            })
            .collect(),
    };
    (state, ports)
}

fn routes(names: &[&str]) -> Vec<RouteSource> {
    names
        .iter()
        .map(|name| RouteSource {
            name: Name::new(*name).expect("valid route name"),
            host: None,
            disabled: false,
        })
        .collect()
}

#[test]
fn builds_hosts_from_the_suffix() {
    let (state, ports) = desired(&["go-hello"]);
    let table = route::build(&state, &routes(&["go-hello"]), &ports, "example.com").unwrap();
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello.example.com");
}

#[test]
fn skips_auto_route_without_a_suffix() {
    let (state, ports) = desired(&["go-hello"]);
    let table = route::build(&state, &[], &ports, "").unwrap();
    assert_eq!(table.len(), 0);
}

#[test]
fn rejects_duplicate_hosts() {
    let (state, ports) = desired(&["go-hello", "go-bye"]);
    let shared = Host::new("shared.example.com").expect("valid host");
    let list = vec![
        RouteSource {
            name: Name::new("go-hello").unwrap(),
            host: Some(shared.clone()),
            disabled: false,
        },
        RouteSource {
            name: Name::new("go-bye").unwrap(),
            host: Some(shared),
            disabled: false,
        },
    ];

    let table = route::build(&state, &list, &ports, "example.com");
    assert!(table.is_err(), "two workloads must not produce one vhost");
}

#[test]
fn unconfigured_workloads_get_no_route() {
    let (mut state, ports) = desired(&["go-hello"]);
    state.apps[0].readiness = platform_domain::Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
    let error = route::build(&state, &routes(&["go-hello"]), &ports, "example.com")
        .expect_err("an unconfigured workload must not get a vhost");
    assert_eq!(
        error,
        RouteError::NotDeployed {
            name: "go-hello".into()
        }
    );
}
