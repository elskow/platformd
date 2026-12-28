#[expect(
    dead_code,
    reason = "shared fixture is only partly exercised by this binary"
)]
mod common;

use common::{Call, Recording};
use platform_domain::{App, Kind, Lifecycle, Name};
use platformd::runtime::activation::{DeploymentAction, Noop};
use platformd::runtime::workloads::{
    activate, activate_with_running, control_deployment, heal, warm_up, State, WorkloadState,
};
use platformd::trace::Trace;
use std::collections::BTreeSet;

fn shop() -> Vec<App> {
    platform_domain::parse(
        "apps:\n\
         \x20 - name: shop-db\n\
         \x20   kind: service\n\
         \x20   health: tcp\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/db@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20   port: 5432\n\
         \x20   deployment: shop\n\
         \x20 - name: shop-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/web@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\
         \x20   port: 8101\n\
         \x20   deployment: shop\n\
         \x20   links: [shop-db]\n",
    )
    .expect("fixture: a two-member deployment")
}

fn name(raw: &str) -> Name {
    Name::new(raw).expect("fixture: valid name")
}

#[test]
fn start_brings_the_database_up_before_the_app() {
    let node = Recording::new();
    let apps = shop();
    let members: Vec<&App> = apps.iter().collect();
    let mut trace = Trace::begin("test", 0);
    control_deployment(&node, "shop", &members, DeploymentAction::Start, &mut trace)
        .expect("start");
    let steps: Vec<&str> = trace.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(
        steps,
        vec![
            "start shop-db",
            "start shop-web",
            "target deployment-shop.target"
        ],
        "the trace keeps the order an operator needs to see"
    );
    assert_eq!(
        node.calls(),
        vec![
            Call::Start(name("shop-db")),
            Call::Start(name("shop-web")),
            Call::ControlDeployment {
                unit: "deployment-shop.target".into(),
                action: DeploymentAction::Start
            },
        ],
        "the database before the app, then the deployment target"
    );
}

#[test]
fn stop_stops_the_app_before_its_database() {
    let node = Recording::new();
    let apps = shop();
    let members: Vec<&App> = apps.iter().collect();
    let mut trace = Trace::begin("test", 0);
    control_deployment(&node, "shop", &members, DeploymentAction::Stop, &mut trace).expect("stop");
    let steps: Vec<&str> = trace.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(
        steps,
        vec![
            "stop shop-web",
            "stop shop-db",
            "target deployment-shop.target"
        ],
        "the trace records the shutdown order"
    );
    assert_eq!(
        node.calls(),
        vec![
            Call::Stop(name("shop-web")),
            Call::Stop(name("shop-db")),
            Call::ControlDeployment {
                unit: "deployment-shop.target".into(),
                action: DeploymentAction::Stop
            },
        ],
        "stop the app, then the database it depends on"
    );
}

#[test]
fn a_failing_stop_aborts_before_its_provider_goes_down() {
    let node = Recording::failing(Call::Stop(name("shop-web")));
    let apps = shop();
    let members: Vec<&App> = apps.iter().collect();
    let mut trace = Trace::begin("test", 0);
    let error = control_deployment(&node, "shop", &members, DeploymentAction::Stop, &mut trace)
        .expect_err("a unit that would not stop must abort the shutdown");
    assert_eq!(error.target, "shop-web");
    let calls = node.calls();
    assert_eq!(
        calls,
        vec![Call::Stop(name("shop-web"))],
        "only the failing stop is tried"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::ControlDeployment { .. })),
        "the target must not stop after the failing member"
    );
}

#[test]
fn heal_skips_stopped_deployments_and_started_targets() {
    let node = Recording::new();
    let desired = platform_domain::parse(
        "apps:\n  - name: shop-web\n    kind: web\n    profile: generic\n    image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    port: 8101\n    deployment: shop\n    links: [shop-db]\n  - name: shop-db\n    kind: service\n    profile: generic\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 5432\n    health: tcp\n    deployment: shop\n",
    )
    .expect("spec");
    let desired = platform_domain::DesiredState {
        apps: desired
            .into_iter()
            .map(|app| platform_domain::CheckedApp {
                app,
                readiness: platform_domain::Readiness::Ready,
            })
            .collect(),
    };
    let mut state = State::default();
    state.stopped_deployments.insert("shop".into());
    let errors = heal(&node, &desired, &state);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        node.calls(),
        Vec::new(),
        "a deliberately stopped deployment must not be healed back up"
    );
}

#[test]
fn heal_reasserts_an_running_deployment() {
    let node = Recording::new();
    let desired = platform_domain::parse(
        "apps:\n  - name: shop-web\n    kind: web\n    profile: generic\n    image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    port: 8101\n    deployment: shop\n    links: [shop-db]\n  - name: shop-db\n    kind: service\n    profile: generic\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 5432\n    health: tcp\n    deployment: shop\n",
    )
    .expect("spec");
    let desired = platform_domain::DesiredState {
        apps: desired
            .into_iter()
            .map(|app| platform_domain::CheckedApp {
                app,
                readiness: platform_domain::Readiness::Ready,
            })
            .collect(),
    };
    let mut state = State::default();
    state.workloads.insert(
        "shop-web".into(),
        WorkloadState {
            lifecycle: Lifecycle::Running,
            port: 8101,
            kind: Kind::Web,
            deployment: Some("shop".into()),
            missing_env_file: None,
            since: 0,
            last_active: 0,
        },
    );
    heal(&node, &desired, &state);
    let calls = node.calls();
    assert!(
        calls.contains(&Call::Start(Name::new("shop-db").expect("name"))),
        "the linked service is started while its web workload is active: {calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::Start(n) if n.as_str() == "shop-web")),
        "a running web workload is not restarted by heal: {calls:?}"
    );
    assert!(
        calls.iter().any(|call| matches!(
            call,
            Call::ControlDeployment { unit, .. } if unit == "deployment-shop.target"
        )),
        "the target is re-asserted: {calls:?}"
    );
}

#[test]
fn heal_against_noop_is_a_noop() {
    let node = Noop;
    let desired = platform_domain::DesiredState { apps: Vec::new() };
    assert!(heal(&node, &desired, &State::default()).is_empty());
}

fn installed(raw: &[(&str, Kind, Option<&str>)]) -> Vec<(Name, Kind, Option<String>)> {
    raw.iter()
        .map(|(name, kind, deployment)| {
            (
                Name::new(*name).expect("name"),
                *kind,
                deployment.map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn activate_reloads_and_restarts_always_on_changed_units() {
    let node = Recording::new();
    let members = installed(&[
        ("shop-web", Kind::Web, None),
        ("shop-db", Kind::Service, None),
    ]);
    let errors = activate(&node, &members, &BTreeSet::new());
    assert!(errors.is_empty(), "{errors:?}");
    let calls = node.calls();
    assert_eq!(calls[0], Call::DaemonReload);
    assert_eq!(calls[1], Call::EnsureNetwork);
    assert!(
        calls.contains(&Call::Restart(Name::new("shop-db").unwrap())),
        "an always-on workload is restarted so unit changes take effect: {calls:?}"
    );
    assert!(
        !calls.contains(&Call::Restart(Name::new("shop-web").unwrap())),
        "a sleeping workload stays asleep until woken: {calls:?}"
    );
}

#[test]
fn activate_restarts_a_web_unit_that_was_running() {
    let node = Recording::new();
    let members = installed(&[("shop-web", Kind::Web, None)]);
    let running = BTreeSet::from([Name::new("shop-web").unwrap()]);
    let errors = activate_with_running(&node, &members, &BTreeSet::new(), &running);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(node
        .calls()
        .contains(&Call::Restart(Name::new("shop-web").unwrap())));
}

#[test]
fn activate_skips_stopped_deployments() {
    let node = Recording::new();
    let members = installed(&[("shop-web", Kind::Web, Some("shop"))]);
    let stopped = BTreeSet::from(["shop".to_string()]);
    activate_with_running(&node, &members, &stopped, &BTreeSet::new());
    assert!(
        !node
            .calls()
            .iter()
            .any(|call| matches!(call, Call::Start(_) | Call::Restart(_) | Call::Stop(_))),
        "a deliberately stopped deployment must not be restarted or woken"
    );
}

#[test]
fn activate_against_noop_makes_no_calls() {
    let members = installed(&[("shop-web", Kind::Web, None)]);
    let errors = activate(&Noop, &members, &BTreeSet::new());
    assert!(errors.is_empty());
}

#[test]
fn warm_up_reports_the_probe_outcome() {
    let node = Recording::new();
    let app: App = serde_yaml::from_str(
        "name: shop-web\nprofile: go\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\n",
    )
    .expect("app");
    let message = warm_up(&node, &app);
    assert!(message.contains("shop-web"), "{message}");
    assert_eq!(
        node.calls(),
        vec![Call::ProbeHealth { port: 9101 }],
        "warming up probes the published container port exactly once"
    );
}
