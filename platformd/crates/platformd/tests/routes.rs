use platform_domain::route::{self, RouteError};
use platform_domain::{DesiredState, Host, Limits, Name, RouteSource};
use std::fmt::Write;

fn desired(names: &[(&str, u16)]) -> DesiredState {
    let yaml = names.iter().fold("apps:\n".to_string(), |mut out, (name, port)| {
        let _ = write!(
            out,
            "  - name: {name}\n    profile: go\n    image: ghcr.io/x/a@sha256:{}\n    port: {port}\n",
            "a".repeat(64)
        );
        out
    });
    let apps = platform_domain::parse(&yaml).expect("valid spec");
    let validated = platform_domain::validate_with(apps, Limits::default()).expect("validated");
    DesiredState {
        apps: validated
            .into_iter()
            .map(|app| platform_domain::CheckedApp {
                app,
                readiness: platform_domain::Readiness::Ready,
            })
            .collect(),
    }
}

fn routes(names: &[&str]) -> Vec<RouteSource> {
    names
        .iter()
        .map(|name| RouteSource {
            name: Name::new(*name).expect("valid route name"),
            host: None,
        })
        .collect()
}

#[test]
fn builds_hosts_from_the_suffix() {
    let table = route::build(
        &desired(&[("go-hello", 8101)]),
        &routes(&["go-hello"]),
        "example.com",
    )
    .unwrap();
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello.example.com");
}

#[test]
fn works_without_a_suffix() {
    let table = route::build(&desired(&[("go-hello", 8101)]), &routes(&["go-hello"]), "").unwrap();
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello");
}

#[test]
fn rejects_duplicate_hosts() {
    let state = desired(&[("go-hello", 8101), ("go-bye", 8102)]);
    let shared = Host::new("shared.example.com").expect("valid host");
    let list = vec![
        RouteSource {
            name: Name::new("go-hello").unwrap(),
            host: Some(shared.clone()),
        },
        RouteSource {
            name: Name::new("go-bye").unwrap(),
            host: Some(shared),
        },
    ];

    let table = route::build(&state, &list, "example.com");
    assert!(table.is_err(), "two workloads must not produce one vhost");
}

#[test]
fn unconfigured_workloads_get_no_route() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].readiness = platform_domain::Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
    let error = route::build(&state, &routes(&["go-hello"]), "example.com")
        .expect_err("an unconfigured workload must not get a vhost");
    assert_eq!(
        error,
        RouteError::NotDeployed {
            name: "go-hello".into()
        }
    );
}
