use super::State;
use crate::runtime::activation::{Activation, OperationError};
use platform_domain::{App, DesiredState, Kind, Lifecycle, Transition};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Default)]
pub struct SleepOutcome {
    pub transitions: Vec<Transition>,
    pub errors: Vec<OperationError>,
}

pub fn warm_sleep(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &mut State,
    now: u64,
    warm_after_secs: u64,
    proxy: Option<&crate::proxy::Proxy>,
) -> SleepOutcome {
    let mut outcome = SleepOutcome::default();
    if warm_after_secs == 0 {
        return outcome;
    }
    let apps: Vec<&App> = desired.deployed().collect();
    let mut deployments: BTreeMap<&str, Vec<&App>> = BTreeMap::new();
    for app in &apps {
        if let Some(deployment) = app.deployment_name() {
            deployments.entry(deployment).or_default().push(*app);
        }
    }

    let mut webs = Vec::new();
    for app in apps
        .iter()
        .copied()
        .filter(|app| app.kind == Kind::Web && !app.always_on)
    {
        if is_stopped(app, state) || job_busy(&deployments, state, app.deployment_name()) {
            continue;
        }
        let Some(workload) = state.workloads.get(app.name.as_str()) else {
            continue;
        };
        if workload.lifecycle != Lifecycle::Running {
            continue;
        }
        let elapsed = now.saturating_sub(last_activity(workload));
        if elapsed >= warm_after_secs && elapsed < app.idle_timeout.secs_value() {
            webs.push(app);
        }
    }
    freeze_all(node, &webs, state, now, proxy, &mut outcome);

    for (deployment, members) in &deployments {
        let web: Vec<&App> = members
            .iter()
            .copied()
            .filter(|app| app.kind == Kind::Web)
            .collect();
        if web.is_empty()
            || state.stopped_deployments.contains(*deployment)
            || job_busy(&deployments, state, Some(*deployment))
        {
            continue;
        }
        if !web.iter().all(|app| frozen(app, state)) {
            continue;
        }
        let needed = needed_outside(&apps, state, members);
        let candidates = members
            .iter()
            .copied()
            .filter(|app| app.kind == Kind::Service)
            .filter(|app| !is_stopped(app, state))
            .filter(|app| !needed.contains(app.name.as_str()))
            .filter(|app| running(app, state))
            .collect::<Vec<_>>();
        freeze_all(node, &candidates, state, now, proxy, &mut outcome);
    }
    outcome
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

    let mut cold_webs = Vec::new();
    for app in apps
        .iter()
        .copied()
        .filter(|app| app.kind == Kind::Web && !app.always_on)
    {
        if is_stopped(app, state) {
            continue;
        }
        let Some(workload) = state.workloads.get(app.name.as_str()) else {
            continue;
        };
        if !matches!(workload.lifecycle, Lifecycle::Running | Lifecycle::Frozen) {
            continue;
        }
        if job_busy(&deployments, state, app.deployment_name()) {
            continue;
        }
        if now.saturating_sub(last_activity(workload)) >= app.idle_timeout.secs_value() {
            cold_webs.push(app);
        }
    }
    stop_all(node, &cold_webs, state, now, &mut outcome);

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
            .filter(|app| resident(app, state))
            .collect::<Vec<_>>();
        stop_all(node, &candidates, state, now, &mut outcome);
    }

    let needed = needed_services(&apps, state, super::control::SleepMode::Enabled);
    let candidates = apps
        .iter()
        .copied()
        .filter(|app| app.kind == Kind::Service)
        .filter(|app| !handled.contains(app.name.as_str()))
        .filter(|app| !is_stopped(app, state))
        .filter(|app| !needed.contains(app.name.as_str()))
        .filter(|app| resident(app, state))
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
        .filter(|app| !is_stopped(app, state) && resident(app, state))
        .fold(0u32, |acc, app| {
            acc.saturating_add(app.mem.mib_value() + app.kind.overhead_mib())
        });
    if running_mib <= budget_mib {
        return outcome;
    }
    let mut evictable: Vec<(&App, u64)> = apps
        .iter()
        .copied()
        .filter(|app| app.auto_sleeps() && !is_stopped(app, state) && resident(app, state))
        .filter_map(|app| {
            state
                .workloads
                .get(app.name.as_str())
                .map(|w| (app, last_activity(w)))
        })
        .collect();
    evictable.sort_by_key(|(_, active_at)| *active_at);
    for (app, _) in evictable {
        if running_mib <= budget_mib {
            break;
        }
        match node.stop_unit(&app.name) {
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

pub fn reclaim_frozen(node: &dyn Activation, transitions: &[Transition]) {
    for transition in transitions {
        if transition.to == Some(Lifecycle::Frozen) {
            let _ = node.reclaim_unit(&transition.name);
        }
    }
}

fn freeze_all(
    node: &dyn Activation,
    candidates: &[&App],
    state: &mut State,
    now: u64,
    proxy: Option<&crate::proxy::Proxy>,
    outcome: &mut SleepOutcome,
) {
    for app in platform_domain::deployment::stop_order(candidates) {
        if let Some(proxy) = proxy {
            if !proxy.try_begin_freezing(app.name.as_str()) {
                continue;
            }
        }
        match node.freeze_unit(&app.name) {
            Ok(()) => {
                if let Some(transition) = state.mark_frozen(&app.name, now) {
                    outcome.transitions.push(transition);
                }
            }
            Err(source) => {
                if let Some(proxy) = proxy {
                    proxy.end_freezing(app.name.as_str());
                }
                outcome.errors.push(OperationError {
                    target: app.name.to_string(),
                    source,
                });
            }
        }
    }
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

fn job_busy(
    deployments: &BTreeMap<&str, Vec<&App>>,
    state: &State,
    deployment: Option<&str>,
) -> bool {
    deployment.is_some_and(|name| {
        deployments.get(name).is_some_and(|members| {
            members
                .iter()
                .any(|app| app.kind == Kind::Job && active(app, state))
        })
    })
}

fn last_activity(workload: &super::state::WorkloadState) -> u64 {
    if workload.lifecycle == Lifecycle::Frozen && workload.last_active > 0 {
        workload.last_active
    } else {
        workload.last_active.max(workload.since)
    }
}

fn running(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| workload.lifecycle == Lifecycle::Running)
}

fn frozen(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| workload.lifecycle == Lifecycle::Frozen)
}

fn resident(app: &App, state: &State) -> bool {
    state
        .workloads
        .get(app.name.as_str())
        .is_some_and(|workload| {
            matches!(workload.lifecycle, Lifecycle::Running | Lifecycle::Frozen)
        })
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
            matches!(
                workload.lifecycle,
                Lifecycle::Running | Lifecycle::Waking | Lifecycle::Frozen
            )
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

pub(super) fn needed_services(
    apps: &[&App],
    state: &State,
    sleep: super::control::SleepMode,
) -> BTreeSet<String> {
    let by_name = apps
        .iter()
        .map(|app| (app.name.as_str(), *app))
        .collect::<BTreeMap<_, _>>();
    let mut needed = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut queue = apps
        .iter()
        .copied()
        .filter(|app| !is_stopped(app, state))
        .filter(|app| {
            active(app, state)
                || (app.kind == Kind::Web
                    && (sleep == super::control::SleepMode::Disabled || app.always_on))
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
        if matches!(
            dependent.lifecycle,
            Lifecycle::Running | Lifecycle::Waking | Lifecycle::Frozen
        ) {
            return false;
        }
        last_active = last_active.max(dependent.since);
    }
    now.saturating_sub(last_active) >= app.idle_timeout.secs_value()
}
