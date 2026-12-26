#[expect(
    dead_code,
    reason = "shared fixture is only partly exercised by this binary"
)]
mod common;

use common::{Call, Recording};
use platform_domain::{App, CheckedApp, DesiredState, Kind, Lifecycle, Name, Readiness};
use platformd::runtime::workloads::{sleep_services, State, WorkloadState};
use std::collections::BTreeMap;

fn desired() -> DesiredState {
    let raw = platform_domain::parse(
        "apps:\n\
         \x20 - name: shop-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/web@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20   port: 8101\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20   links: [shop-db]\n\
         \x20 - name: shop-db\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/db@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\
         \x20   port: 5432\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20 - name: shop-cache\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/cache@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n\
         \x20   port: 6379\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n",
    )
    .expect("fixture");
    app_list(raw)
}

fn chained() -> DesiredState {
    let raw = platform_domain::parse(
        "apps:\n\
         \x20 - name: shop-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/web@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20   port: 8101\n\
         \x20   idle_timeout: 10m\n\
         \x20   links: [shop-db]\n\
         \x20 - name: shop-db\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/db@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\
         \x20   port: 5432\n\
         \x20   idle_timeout: 10m\n\
         \x20   links: [shop-cache]\n\
         \x20 - name: shop-cache\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/cache@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n\
         \x20   port: 6379\n\
         \x20   idle_timeout: 10m\n",
    )
    .expect("fixture");
    app_list(raw)
}

fn deployed_chain() -> DesiredState {
    let raw = platform_domain::parse(
        "apps:\n\
         \x20 - name: shop-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/web@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20   port: 8101\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20   links: [shop-db]\n\
         \x20 - name: shop-db\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/db@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\
         \x20   port: 5432\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20   links: [shop-cache]\n\
         \x20 - name: shop-cache\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/cache@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n\
         \x20   port: 6379\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n",
    )
    .expect("fixture");
    app_list(raw)
}

fn external_dependent() -> DesiredState {
    let raw = platform_domain::parse(
        "apps:\n\
         \x20 - name: shop-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/web@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20   port: 8101\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20   links: [shop-db]\n\
         \x20 - name: shop-db\n\
         \x20   kind: service\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/db@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\
         \x20   port: 5432\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: shop\n\
         \x20 - name: other-web\n\
         \x20   kind: web\n\
         \x20   profile: generic\n\
         \x20   image: ghcr.io/x/other@sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd\n\
         \x20   port: 8102\n\
         \x20   idle_timeout: 10m\n\
         \x20   deployment: other\n\
         \x20   links: [shop-db]\n",
    )
    .expect("fixture");
    app_list(raw)
}

fn app_list(apps: Vec<App>) -> DesiredState {
    DesiredState {
        apps: apps
            .into_iter()
            .map(|app| CheckedApp {
                app,
                readiness: Readiness::Ready,
            })
            .collect(),
    }
}

fn name(raw: &str) -> Name {
    Name::new(raw).expect("fixture: valid name")
}

fn workload(lifecycle: Lifecycle, kind: Kind, since: u64) -> WorkloadState {
    WorkloadState {
        lifecycle,
        port: 8101,
        kind,
        deployment: None,
        missing_env_file: None,
        since,
        last_active: since,
        last_bridge_cpu_usec: 0,
    }
}

fn state(entries: &[(&str, Lifecycle, Kind, u64)]) -> State {
    State {
        workloads: entries
            .iter()
            .map(|(name, lifecycle, kind, since)| {
                ((*name).to_string(), workload(*lifecycle, *kind, *since))
            })
            .collect::<BTreeMap<_, _>>(),
        ..State::default()
    }
}

#[test]
fn an_active_web_workload_keeps_its_service_running() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Running, Kind::Web, 0),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
        ("shop-cache", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &desired(), &mut state, 10_000);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(outcome.transitions, Vec::new());
    assert!(
        node.calls().is_empty(),
        "a live web workload gates every service in its deployment"
    );
}

#[test]
fn a_service_sleeps_after_its_last_dependent_has_been_idle() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 0),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &desired(), &mut state, 601);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(node.calls(), vec![Call::Stop(name("shop-db"))]);
    assert_eq!(
        state.workloads["shop-db"].lifecycle,
        Lifecycle::Asleep,
        "the controller owns the sleep transition"
    );
    assert_eq!(outcome.transitions.len(), 1);
    assert_eq!(outcome.transitions[0].to, Some(Lifecycle::Asleep));
}

#[test]
fn a_sleeping_web_releases_the_deployment_without_a_second_idle_window() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 500),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &desired(), &mut state, 501);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(node.calls(), vec![Call::Stop(name("shop-db"))]);
    assert_eq!(
        state.workloads["shop-db"].lifecycle,
        Lifecycle::Asleep,
        "the sleeping web is the deployment idle clock"
    );
}

#[test]
fn a_sleeping_web_sleeps_its_services_in_reverse_dependency_order() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 500),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
        ("shop-cache", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &deployed_chain(), &mut state, 501);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(
        node.calls(),
        vec![Call::Stop(name("shop-db")), Call::Stop(name("shop-cache"))],
        "dependents stop before their providers"
    );
    assert_eq!(state.workloads["shop-db"].lifecycle, Lifecycle::Asleep);
    assert_eq!(state.workloads["shop-cache"].lifecycle, Lifecycle::Asleep);
}

#[test]
fn an_external_dependent_keeps_a_deployment_service_running() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 500),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
        ("other-web", Lifecycle::Running, Kind::Web, 0),
    ]);
    let outcome = sleep_services(&node, &external_dependent(), &mut state, 501);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert!(
        node.calls().is_empty(),
        "another deployment still links to shop-db"
    );
    assert_eq!(state.workloads["shop-db"].lifecycle, Lifecycle::Running);
}

#[test]
fn a_running_service_blocks_its_own_upstream_until_it_stops() {
    let node = Recording::new();
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 0),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
        ("shop-cache", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &chained(), &mut state, 601);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(node.calls(), vec![Call::Stop(name("shop-db"))]);
    assert_eq!(state.workloads["shop-db"].lifecycle, Lifecycle::Asleep);

    let outcome = sleep_services(&node, &chained(), &mut state, 1_202);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(
        &node.calls()[1..],
        &[Call::Stop(name("shop-cache"))],
        "the downstream service waits for its own dependent"
    );
    assert_eq!(state.workloads["shop-cache"].lifecycle, Lifecycle::Asleep);
}

#[test]
fn a_service_without_dependents_sleeps_after_its_own_idle_window() {
    let node = Recording::new();
    let mut desired = desired();
    desired
        .apps
        .retain(|checked| checked.app.name.as_str() == "shop-db");
    let mut state = state(&[("shop-db", Lifecycle::Running, Kind::Service, 0)]);
    let outcome = sleep_services(&node, &desired, &mut state, 601);
    assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    assert_eq!(node.calls(), vec![Call::Stop(name("shop-db"))]);
}

#[test]
fn a_stopped_deployment_is_not_slept_by_the_controller() {
    let node = Recording::new();
    let mut state = state(&[("shop-db", Lifecycle::Running, Kind::Service, 0)]);
    state.stopped_deployments.insert("shop".into());
    let outcome = sleep_services(&node, &desired(), &mut state, 10_000);
    assert_eq!(outcome.transitions, Vec::new());
    assert_eq!(node.calls(), Vec::new());
}

#[test]
fn a_failed_stop_keeps_the_service_awake() {
    let node = Recording::failing(Call::Stop(name("shop-db")));
    let mut state = state(&[
        ("shop-web", Lifecycle::Asleep, Kind::Web, 0),
        ("shop-db", Lifecycle::Running, Kind::Service, 0),
    ]);
    let outcome = sleep_services(&node, &desired(), &mut state, 601);
    assert_eq!(outcome.errors.len(), 1);
    assert_eq!(state.workloads["shop-db"].lifecycle, Lifecycle::Running);
}
