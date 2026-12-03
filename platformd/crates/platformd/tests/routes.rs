use platform_domain::DesiredState;
use platformd::runtime::routes::RouteTable;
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
    let validated = platform_domain::validate(apps).expect("validated");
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

#[test]
fn builds_hosts_from_the_suffix() {
    let table = RouteTable::build(&desired(&[("go-hello", 8101)]), "example.com").unwrap();
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello.example.com");
}

#[test]
fn works_without_a_suffix() {
    let table = RouteTable::build(&desired(&[("go-hello", 8101)]), "").unwrap();
    assert_eq!(table.as_slice()[0].host.as_str(), "go-hello");
}

#[test]
fn rejects_duplicate_hosts() {
    let mut state = desired(&[("go-hello", 8101)]);
    let mut second = state.apps[0].app.clone();
    second.port = platform_domain::DeclaredPort::new(8102).unwrap();
    second.name = platform_domain::Name::new("go-hello").unwrap();
    state.apps.push(platform_domain::CheckedApp {
        app: second,
        readiness: platform_domain::Readiness::Ready,
    });

    let table = RouteTable::build(&state, "example.com");
    assert!(
        table.is_err(),
        "duplicate names must not produce two vhosts"
    );
}

#[test]
fn unconfigured_workloads_get_no_route() {
    let mut state = desired(&[("go-hello", 8101)]);
    state.apps[0].readiness = platform_domain::Readiness::MissingEnvFile {
        path: "/missing.env".into(),
        reason: "missing".into(),
    };
    let table = RouteTable::build(&state, "example.com").unwrap();
    assert!(table.is_empty());
}
