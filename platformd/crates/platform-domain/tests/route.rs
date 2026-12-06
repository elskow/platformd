use platform_domain::route::{build, RouteError};
use platform_domain::{
    CheckedApp, DeclaredPort, DesiredState, Limits, Name, Readiness, RouteSource,
};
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
            .map(|app| CheckedApp {
                app,
                readiness: Readiness::Ready,
            })
            .collect(),
    }
}

fn routed(name: &str) -> RouteSource {
    RouteSource {
        name: Name::new(name).expect("valid name"),
        host: None,
    }
}

#[test]
fn builds_hosts_from_the_suffix() {
    let table = build(
        &desired(&[("go-hello", 8101)]),
        &[routed("go-hello")],
        "example.com",
    )
    .expect("routes");
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello.example.com");
}

#[test]
fn works_without_a_suffix() {
    let table = build(&desired(&[("go-hello", 8101)]), &[routed("go-hello")], "").expect("routes");
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello");
}

#[test]
fn rejects_duplicate_hosts() {
    let mut state = desired(&[("go-hello", 8101)]);
    let mut second = state.apps[0].app.clone();
    second.port = DeclaredPort::new(8102).expect("managed port");
    second.name = Name::new("go-hello").expect("valid");
    state.apps.push(CheckedApp {
        app: second,
        readiness: Readiness::Ready,
    });

    let error = build(
        &state,
        &[routed("go-hello"), routed("go-hello")],
        "example.com",
    )
    .expect_err("duplicate names must not produce two vhosts");
    assert_eq!(
        error.to_string(),
        "two workloads would answer on go-hello.example.com"
    );
}

#[test]
fn unconfigured_workloads_get_no_route() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].readiness = Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
    let table = build(&state, &[], "example.com").expect("routes");
    assert_eq!(table.len(), 0);
    let error = build(&state, &[routed("go-hello")], "example.com")
        .expect_err("an unconfigured app must not get a vhost");
    assert_eq!(
        error,
        RouteError::NotDeployed {
            name: "go-hello".into(),
        }
    );
}

#[test]
fn a_bad_suffix_names_the_app_and_reason() {
    let error = build(
        &desired(&[("go-hello", 8101)]),
        &[routed("go-hello")],
        "bad_suffix",
    )
    .expect_err("invalid host");
    assert_eq!(
        error,
        RouteError::BadHost {
            name: "go-hello".into(),
            reason: "invalid host \"go-hello.bad_suffix\"".into(),
        }
    );
    assert_eq!(
        error.to_string(),
        "go-hello: cannot build a host from the configured suffix (invalid host \"go-hello.bad_suffix\")"
    );
}

#[test]
fn a_web_workload_without_a_managed_port_is_not_routable() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].app.port = DeclaredPort::new(5432).expect("native port");
    let error = build(&state, &[routed("go-hello")], "example.com").expect_err("no managed port");
    assert_eq!(
        error,
        RouteError::NotRoutable {
            name: "go-hello".into(),
        }
    );
    assert_eq!(
        error.to_string(),
        "go-hello: only a web workload with a managed port can be routed"
    );
}
