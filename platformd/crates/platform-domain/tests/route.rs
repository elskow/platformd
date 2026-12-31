use platform_domain::route::{build, RouteError};
use platform_domain::{
    CheckedApp, DesiredState, Host, Limits, Name, Ports, Readiness, RouteSource,
};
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
            .map(|app| CheckedApp {
                app,
                readiness: Readiness::Ready,
            })
            .collect(),
    };
    (state, ports)
}

fn routed(name: &str) -> RouteSource {
    RouteSource {
        name: Name::new(name).expect("valid name"),
        host: None,
        disabled: false,
    }
}

#[test]
fn auto_routes_web_apps_from_the_suffix() {
    let (state, ports) = desired(&["go-hello"]);
    let table = build(&state, &[], &ports, "example.com").expect("routes");
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].host.as_str(), "go-hello.example.com");
    assert_eq!(table[0].port.get(), 8100);
}

#[test]
fn skips_silently_when_suffix_is_empty_and_no_explicit_route() {
    let (state, ports) = desired(&["go-hello"]);
    let table = build(&state, &[], &ports, "").expect("routes");
    assert_eq!(table, Vec::new());
}

#[test]
fn custom_host_override_and_disabled_opt_out_work() {
    let (state, ports) = desired(&["go-hello", "go-hidden"]);
    let custom = RouteSource {
        name: Name::new("go-hello").unwrap(),
        host: Some(Host::new("app.example.org").unwrap()),
        disabled: false,
    };
    let hidden = RouteSource {
        name: Name::new("go-hidden").unwrap(),
        host: None,
        disabled: true,
    };
    let table = build(&state, &[custom, hidden], &ports, "example.com").expect("routes");
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].name.as_str(), "go-hello");
    assert_eq!(table[0].host.as_str(), "app.example.org");
}

#[test]
fn rejects_duplicate_hosts() {
    let (state, ports) = desired(&["go-hello", "go-other"]);
    let r1 = RouteSource {
        name: Name::new("go-hello").unwrap(),
        host: Some(Host::new("shared.example.com").unwrap()),
        disabled: false,
    };
    let r2 = RouteSource {
        name: Name::new("go-other").unwrap(),
        host: Some(Host::new("shared.example.com").unwrap()),
        disabled: false,
    };
    let error =
        build(&state, &[r1, r2], &ports, "example.com").expect_err("duplicate hosts must fail");
    assert_eq!(
        error.to_string(),
        "two workloads would answer on shared.example.com"
    );
}

#[test]
fn unconfigured_workloads_get_no_route() {
    let (mut state, ports) = desired(&["go-hello"]);
    state.apps[0].readiness = Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
    let table = build(&state, &[], &ports, "example.com").expect("routes");
    assert_eq!(table.len(), 0);
    let error = build(&state, &[routed("go-hello")], &ports, "example.com")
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
    let (state, ports) = desired(&["go-hello"]);
    let error = build(&state, &[routed("go-hello")], &ports, "bad_suffix").expect_err("bad host");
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
fn a_web_workload_without_an_assigned_proxy_port_is_not_routable() {
    let (state, _ports) = desired(&["go-hello"]);
    let empty_ports = Ports::default();
    let error = build(&state, &[routed("go-hello")], &empty_ports, "example.com")
        .expect_err("no proxy port");
    assert_eq!(
        error,
        RouteError::NotRoutable {
            name: "go-hello".into(),
        }
    );
    assert_eq!(
        error.to_string(),
        "go-hello: only a web workload with an assigned proxy port can be routed"
    );
}
