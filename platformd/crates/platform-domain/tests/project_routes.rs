use platform_domain::route::{build, RouteError};
use platform_domain::{
    CheckedApp, DeclaredPort, DesiredState, Health, Kind, Limits, Name, Readiness, RouteSource,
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
fn an_explicit_list_routes_only_the_named_app() {
    let state = desired(&[("go-hello", 8101), ("go-world", 8102)]);
    let table = build(&state, &[routed("go-world")], "example.com").expect("routes");
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].name, Name::new("go-world").expect("valid"));
    assert_eq!(table[0].host.as_str(), "go-world.example.com");
    assert_eq!(table[0].port.get(), 8102);
}

#[test]
fn an_empty_list_routes_nothing() {
    let state = desired(&[("go-hello", 8101)]);
    let table = build(&state, &[], "example.com").expect("routes");
    assert_eq!(table.len(), 0);
}

#[test]
fn an_unconfigured_app_gets_no_route() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].readiness = Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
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
fn a_service_is_not_routable() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].app.kind = Kind::Service;
    state.apps[0].app.health = Health::Tcp;
    state.apps[0].app.port = DeclaredPort::new(9001).expect("native port");
    let error = build(&state, &[routed("go-hello")], "example.com").expect_err("a service");
    assert_eq!(
        error,
        RouteError::NotRoutable {
            name: "go-hello".into(),
        }
    );
}

#[test]
fn an_unknown_name_is_rejected() {
    let state = desired(&[("go-hello", 8101)]);
    let error = build(&state, &[routed("go-missing")], "example.com").expect_err("no app");
    assert_eq!(
        error,
        RouteError::UnknownApp {
            name: "go-missing".into(),
        }
    );
}
