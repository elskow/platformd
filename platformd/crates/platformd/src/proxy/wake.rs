use super::handle::RouteRuntime;
use crate::context::Api;
use crate::runtime::activation::{Activation, Systemd};
use crate::runtime::workloads::{Lifecycle, State, StateError};
use platform_domain::{App, Name};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wake {
    Ready,
    Starting,
    Unavailable,
}

enum Quick {
    Running,
    Waking,
    Unavailable,
    Other,
}

pub(super) async fn ensure_ready(api: &Arc<Api>, route: &RouteRuntime) -> Wake {
    let revision = api.store.revision();
    if let Some(wake) = route.cached_wake(revision) {
        return wake;
    }
    let name = &route.route.name;
    let quick = api
        .store
        .read(api.state_path_ref(), |state| quick_state(state, name));
    let wake = match quick {
        Ok(Quick::Running) => Wake::Ready,
        Ok(Quick::Waking) => Wake::Starting,
        Ok(Quick::Unavailable) => Wake::Unavailable,
        Ok(Quick::Other) | Err(_) => {
            let owned = name.clone();
            let api = Arc::clone(api);
            tokio::task::spawn_blocking(move || wake_blocking(&api, &owned))
                .await
                .unwrap_or(Wake::Unavailable)
        }
    };
    if api.store.revision() == revision {
        route.cache_wake(revision, wake);
    }
    wake
}

fn quick_state(state: &State, name: &Name) -> Quick {
    let Some(workload) = state.workloads.get(name.as_str()) else {
        return Quick::Unavailable;
    };
    if workload
        .deployment
        .as_deref()
        .is_some_and(|deployment| state.stopped_deployments.contains(deployment))
    {
        return Quick::Unavailable;
    }
    match workload.lifecycle {
        Lifecycle::Running => Quick::Running,
        Lifecycle::Waking => Quick::Waking,
        Lifecycle::Unconfigured => Quick::Unavailable,
        Lifecycle::Asleep | Lifecycle::Stopped | Lifecycle::Failed | Lifecycle::Frozen => {
            Quick::Other
        }
    }
}

fn wake_blocking(api: &Api, name: &Name) -> Wake {
    let _serial = api.proxy.lock_wake();
    let now = crate::unix_now();
    let current = api
        .store
        .read(api.state_path_ref(), |state| {
            match quick_state(state, name) {
                Quick::Unavailable => None,
                _ => state
                    .workloads
                    .get(name.as_str())
                    .map(|workload| workload.lifecycle),
            }
        })
        .ok()
        .flatten();
    let Some(lifecycle) = current else {
        return Wake::Unavailable;
    };
    match lifecycle {
        Lifecycle::Running => Wake::Ready,
        Lifecycle::Waking => Wake::Starting,
        Lifecycle::Frozen => thaw_locked(api, name, now),
        Lifecycle::Asleep | Lifecycle::Stopped | Lifecycle::Failed => {
            start_locked(api, name, lifecycle, now)
        }
        Lifecycle::Unconfigured => Wake::Unavailable,
    }
}

fn thaw_locked(api: &Api, name: &Name, now: u64) -> Wake {
    let cached_apps = api.proxy.apps();
    let fleet = if cached_apps.is_none() {
        api.fleet().ok()
    } else {
        None
    };
    let apps: &[App] = cached_apps
        .as_deref()
        .or_else(|| fleet.as_ref().map(|fleet| fleet.apps.as_slice()))
        .unwrap_or(&[]);
    let Ok(names) = api
        .store
        .read(api.state_path_ref(), |state| thaw_set(name, state, apps))
    else {
        return Wake::Unavailable;
    };
    let node = Systemd;
    let thawed: BTreeSet<Name> = if names.len() <= 1 {
        names
            .iter()
            .filter(|unit| node.thaw_unit(unit).is_ok())
            .cloned()
            .collect()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = names
                .iter()
                .map(|unit| {
                    scope.spawn(move || {
                        let node = Systemd;
                        node.thaw_unit(unit).is_ok().then(|| unit.clone())
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok().flatten())
                .collect()
        })
    };
    let _ = api.store.update(api.state_path_ref(), |state| {
        for unit in &thawed {
            state.thaw(unit, now);
        }
        if let Some(workload) = state.workloads.get_mut(name.as_str()) {
            workload.last_active = now;
        }
        Ok::<(), StateError>(())
    });
    api.notify_state();
    api.request_reconcile();
    if thawed.contains(name) {
        Wake::Ready
    } else {
        Wake::Starting
    }
}

fn thaw_set(web: &Name, state: &State, apps: &[App]) -> Vec<Name> {
    let mut selected = BTreeSet::new();
    let mut queue = VecDeque::new();
    let index: BTreeMap<&str, &App> = apps.iter().map(|app| (app.name.as_str(), app)).collect();
    let Some(web_app) = index.get(web.as_str()).copied() else {
        selected.insert(web.clone());
        return selected.into_iter().collect();
    };
    queue.push_back(web_app);
    if let Some(deployment) = web_app.deployment_name() {
        for member in apps
            .iter()
            .filter(|app| app.deployment_name() == Some(deployment))
        {
            queue.push_back(member);
        }
    }
    let mut seen = BTreeSet::new();
    while let Some(app) = queue.pop_front() {
        if !seen.insert(app.name.clone()) {
            continue;
        }
        let frozen = state
            .workloads
            .get(app.name.as_str())
            .is_some_and(|workload| workload.lifecycle == Lifecycle::Frozen);
        if app.name == *web || frozen {
            selected.insert(app.name.clone());
        }
        for link in &app.links {
            if let Some(provider) = index.get(link.as_str()).copied() {
                queue.push_back(provider);
            }
        }
    }
    selected.into_iter().collect()
}

fn start_locked(api: &Api, name: &Name, lifecycle: Lifecycle, now: u64) -> Wake {
    let node = Systemd;
    if lifecycle == Lifecycle::Failed {
        let _ = node.reset_failed(name);
    }
    if node.start_unit(name).is_err() {
        return Wake::Unavailable;
    }
    let _ = api.store.update(api.state_path_ref(), |state| {
        state.mark_waking(name, now);
        if let Some(workload) = state.workloads.get_mut(name.as_str()) {
            workload.last_active = now;
        }
        Ok::<(), StateError>(())
    });
    api.notify_state();
    api.request_reconcile();
    match api
        .store
        .read(api.state_path_ref(), |state| {
            state.workloads.get(name.as_str()).map(|w| w.lifecycle)
        })
        .ok()
        .flatten()
    {
        Some(Lifecycle::Running) => Wake::Ready,
        _ => Wake::Starting,
    }
}
