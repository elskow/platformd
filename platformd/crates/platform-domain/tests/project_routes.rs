use platform_domain::route::{build, RouteError};
use platform_domain::{
    CheckedApp, DesiredState, Health, Kind, Limits, Name, Ports, Readiness, RouteSource,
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
fn all_ready_web_apps_are_auto_routed() {
    let (state, ports) = desired(&["go-hello", "go-world"]);
    let table = build(&state, &[], &ports, "example.com").expect("routes");
    assert_eq!(table.len(), 2);
    assert_eq!(table[0].name, Name::new("go-hello").expect("valid"));
    assert_eq!(table[0].host.as_str(), "go-hello.example.com");
    assert_eq!(table[0].port.get(), 8100);
    assert_eq!(table[1].name, Name::new("go-world").expect("valid"));
    assert_eq!(table[1].host.as_str(), "go-world.example.com");
    assert_eq!(table[1].port.get(), 8101);
}

#[test]
fn disabled_route_suppresses_auto_route() {
    let (state, ports) = desired(&["go-hello", "go-world"]);
    let disabled = RouteSource {
        name: Name::new("go-hello").expect("valid"),
        host: None,
        disabled: true,
    };
    let table = build(&state, &[disabled], &ports, "example.com").expect("routes");
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].name.as_str(), "go-world");
}

#[test]
fn an_unconfigured_app_gets_no_route() {
    let (mut state, ports) = desired(&["go-hello"]);
    state.apps[0].readiness = Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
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
fn a_service_is_not_routable() {
    let (mut state, ports) = desired(&["go-hello"]);
    state.apps[0].app.kind = Kind::Service;
    state.apps[0].app.health = Health::Tcp;
    state.apps[0].app.port = Some(9001);
    let error = build(&state, &[routed("go-hello")], &ports, "example.com")
        .expect_err("a service");
    assert_eq!(
        error,
        RouteError::NotRoutable {
            name: "go-hello".into(),
        }
    );
}

#[test]
fn an_unknown_name_is_rejected() {
    let (state, ports) = desired(&["go-hello"]);
    let error = build(&state, &[routed("go-missing")], &ports, "example.com")
        .expect_err("no app");
    assert_eq!(
        error,
        RouteError::UnknownApp {
            name: "go-missing".into(),
        }
    );
}
