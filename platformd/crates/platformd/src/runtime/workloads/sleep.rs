use super::State;
use crate::runtime::activation::{Activation, OperationError};
use platform_domain::{App, DesiredState, Kind, Lifecycle, Transition};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Default)]
pub struct SleepOutcome {
    pub transitions: Vec<Transition>,
    pub errors: Vec<OperationError>,
}

pub fn sleep_services(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &mut State,
    now: u64,
) -> SleepOutcome {
    let apps: Vec<&App> = desired.deployed().collect();
    let mut outcome = SleepOutcome::default();
    let mut handled = BTreeSet::new();

    let mut deployments: BTreeMap<&str, Vec<&App>> = BTreeMap::new();
    for app in &apps {
        if let Some(deployment) = app.deployment_name() {
            deployments.entry(deployment).or_default().push(*app);
        }
    }

    for (deployment, members) in deployments {
        let web: Vec<&App> = members
            .iter()
            .copied()
            .filter(|app| app.kind == Kind::Web)
            .collect();
        if web.is_empty() || state.stopped_deployments.contains(deployment) {
            continue;
        }
        for app in &members {
            handled.insert(app.name.to_string());
        }
        if !web.iter().all(|app| asleep(app, state)) {
            continue;
        }
        if members
            .iter()
            .any(|app| app.kind == Kind::Job && active(app, state))
        {
            continue;
        }
        let needed = needed_outside(&apps, state, &members);
        let candidates = members
            .iter()
            .copied()
            .filter(|app| app.kind == Kind::Service)
            .filter(|app| !is_stopped(app, state))
            .filter(|app| !needed.contains(app.name.as_str()))
            .filter(|app| running(app, state))
            .collect::<Vec<_>>();
        stop_all(node, &candidates, state, now, &mut outcome);
    }

    let needed = needed_services(&apps, state);
    let candidates = apps
        .iter()
        .copied()
        .filter(|app| app.kind == Kind::Service)
        .filter(|app| !handled.contains(app.name.as_str()))
        .filter(|app| !is_stopped(app, state))
        .filter(|app| !needed.contains(app.name.as_str()))
        .filter(|app| running(app, state))
        .filter(|app| idle(app, &apps, state, now))
        .collect::<Vec<_>>();
    stop_all(node, &candidates, state, now, &mut outcome);

    outcome
}

pub fn evict_lru_over_budget(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &mut State,
    budget_mib: u32,
    now: u64,
) -> SleepOutcome {
    let mut outcome = SleepOutcome::default();
    let apps: Vec<&App> = desired.deployed().collect();
    let mut running_mib: u32 = apps
        .iter()
        .filter(|app| !is_stopped(app, state) && running(app, state))
        .fold(0u32, |acc, app| {
            acc.saturating_add(app.mem.mib_value() + app.kind.overhead_mib())
        });
    if running_mib <= budget_mib {
        return outcome;
    }
    let mut evictable: Vec<(&App, u64)> = apps
        .iter()
        .copied()
        .filter(|app| app.kind == Kind::Web && !is_stopped(app, state) && running(app, state))
        .filter_map(|app| {
            state
                .workloads
                .get(app.name.as_str())
                .map(|w| (app, w.last_active.max(w.since)))
        })
        .collect();
    evictable.sort_by_key(|(_, active_at)| *active_at);
    for (app, _) in evictable {
        if running_mib <= budget_mib {
            break;
        }
        // Stop the bridge so `BindsTo=` stops the container while returning the
        // listening socket to systemd for wake-on-request.
        match node.stop_bridge(&app.name) {
            Ok(()) => {
                if let Some(transition) = state.mark_asleep(&app.name, now) {
                    outcome.transitions.push(transition);
                }
                running_mib =
                    running_mib.saturating_sub(app.mem.mib_value() + app.kind.overhead_mib());
            }
            Err(source) => outcome.errors.push(OperationError {
                target: app.name.to_string(),
                source,
            }),
        }
    }
    outcome
}

fn stop_all(
    node: &dyn Activation,
    candidates: &[&App],
    state: &mut State,
    now: u64,
    outcome: &mut SleepOutcome,
) {
    for app in platform_domain::deployment::stop_order(candidates) {
        match node.stop_unit(&app.name) {
            Ok(()) => {
                if let Some(transition) = state.mark_asleep(&app.name, now) {
                    outcome.transitions.push(transition);
                }
            }
            Err(source) => outcome.errors.push(OperationError {
                target: app.name.to_string(),
                source,
            }),
        }
    }
}

fn running(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| workload.lifecycle == Lifecycle::Running)
}

fn asleep(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| workload.lifecycle == Lifecycle::Asleep)
}

fn active(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| {
            matches!(workload.lifecycle, Lifecycle::Running | Lifecycle::Waking)
        })
}

fn needed_outside(apps: &[&App], state: &State, members: &[&App]) -> BTreeSet<String> {
    let by_name = apps
        .iter()
        .map(|app| (app.name.as_str(), *app))
        .collect::<BTreeMap<_, _>>();
    let in_group = members
        .iter()
        .map(|app| app.name.as_str())
        .collect::<BTreeSet<_>>();
    let mut needed = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut queue = apps
        .iter()
        .copied()
        .filter(|app| !in_group.contains(app.name.as_str()))
        .filter(|app| !is_stopped(app, state))
        .filter(|app| active(app, state))
        .collect::<VecDeque<_>>();

    while let Some(app) = queue.pop_front() {
        if !visited.insert(app.name.as_str()) {
            continue;
        }
        for link in &app.links {
            let Some(provider) = by_name.get(link.as_str()) else {
                continue;
            };
            if in_group.contains(provider.name.as_str()) && provider.kind == Kind::Service {
                needed.insert(provider.name.to_string());
            }
            queue.push_back(provider);
        }
    }
    needed
}

pub(super) fn needed_services(apps: &[&App], state: &State) -> BTreeSet<String> {
    let by_name = apps
        .iter()
        .map(|app| (app.name.as_str(), *app))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut needed = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut queue = apps
        .iter()
        .copied()
        .filter(|app| !is_stopped(app, state))
        .filter(|app| {
            state
                .workloads
                .get(app.name.as_str())
                .is_some_and(|workload| {
                    matches!(workload.lifecycle, Lifecycle::Running | Lifecycle::Waking)
                })
        })
        .collect::<VecDeque<_>>();

    while let Some(app) = queue.pop_front() {
        if !visited.insert(app.name.as_str()) {
            continue;
        }
        for link in &app.links {
            let Some(provider) = by_name.get(link.as_str()) else {
                continue;
            };
            if is_stopped(provider, state) {
                continue;
            }
            if provider.kind == Kind::Service {
                needed.insert(provider.name.to_string());
            }
            queue.push_back(provider);
        }
    }
    needed
}

fn is_stopped(app: &App, state: &State) -> bool {
    app.deployment_name()
        .is_some_and(|deployment| state.stopped_deployments.contains(deployment))
}

fn idle(app: &App, apps: &[&App], state: &State, now: u64) -> bool {
    let Some(workload) = state.workloads.get(app.name.as_str()) else {
        return false;
    };
    let mut last_active = workload.since;
    for dependent in apps.iter().copied().filter(|candidate| {
        candidate
            .links
            .iter()
            .any(|link| link.as_str() == app.name.as_str())
    }) {
        let Some(dependent) = state.workloads.get(dependent.name.as_str()) else {
            return false;
        };
        if matches!(dependent.lifecycle, Lifecycle::Running | Lifecycle::Waking) {
            return false;
        }
        last_active = last_active.max(dependent.since);
    }
    now.saturating_sub(last_active) >= app.idle_timeout.secs_value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_domain::{App, CheckedApp, DesiredState, Readiness};
    use std::collections::BTreeMap;

    fn app(name: &str, kind: Kind, links: &[&str]) -> App {
        let yaml = format!(
            "name: {name}\nkind: {}\nprofile: generic\nmem: 128MiB\nimage: ghcr.io/x/{name}@sha256:{}\nport: 8101\nidle_timeout: 10m\nlinks: [{}]\n",
            kind.label(),
            "a".repeat(64),
            links.join(", ")
        );
        let mut app: App = serde_yaml::from_str(&yaml).expect("app");
        app.kind = kind;
        app
    }

    fn desired(apps: Vec<App>) -> DesiredState {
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

    fn workload(lifecycle: Lifecycle, since: u64) -> super::super::WorkloadState {
        super::super::WorkloadState {
            lifecycle,
            port: 8101,
            kind: Kind::Service,
            deployment: None,
            missing_env_file: None,
            since,
            last_active: since,
            last_bridge_cpu_usec: 0,
        }
    }

    #[test]
    fn an_active_dependent_requires_its_service() {
        let apps = desired(vec![
            app("shop-web", Kind::Web, &["shop-db"]),
            app("shop-db", Kind::Service, &[]),
        ]);
        let deployed = apps.deployed().collect::<Vec<_>>();
        let state = State {
            workloads: BTreeMap::from([("shop-web".into(), workload(Lifecycle::Running, 0))]),
            ..State::default()
        };
        assert!(needed_services(&deployed, &state).contains("shop-db"));
    }

    #[test]
    fn a_service_chain_requires_every_link() {
        let apps = desired(vec![
            app("shop-web", Kind::Web, &["shop-db"]),
            app("shop-db", Kind::Service, &["shop-cache"]),
            app("shop-cache", Kind::Service, &[]),
        ]);
        let deployed = apps.deployed().collect::<Vec<_>>();
        let state = State {
            workloads: BTreeMap::from([("shop-web".into(), workload(Lifecycle::Running, 0))]),
            ..State::default()
        };
        let needed = needed_services(&deployed, &state);
        assert!(needed.contains("shop-db"));
        assert!(needed.contains("shop-cache"));
    }
}
