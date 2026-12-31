use crate::runtime::backup;
use crate::runtime::config::Retention;
use crate::runtime::helper::{ApplyOutcome, HelperClient};
use crate::runtime::install::InstallDirs;
use crate::runtime::projects::{Fleet, Projects};
use crate::runtime::retention;
use crate::runtime::snapshot;
use crate::runtime::workloads::{State, StateError, StateStore};
use platform_domain::{DesiredState, Name, Route};
use std::path::Path;
use std::sync::Mutex;

pub(super) struct PostApply<'a> {
    pub store: &'a StateStore,
    pub state_path: &'a Path,
    pub snapshot_path: &'a Path,
    pub helper_socket: &'a Path,
    pub backups_dir: &'a Path,
    pub dirs: &'a InstallDirs,
    pub retention: Retention,
    pub manage_systemd: bool,
    pub desired: &'a DesiredState,
    pub live_names: &'a [Name],
    pub routes: &'a [Route],
    pub pages_key: &'a str,
    pub applied_publication: &'a Mutex<Option<crate::runtime::branding::NginxPublication>>,
    pub projects: Option<&'a Projects>,
    pub should_cleanup: bool,
    pub now: u64,
}

pub(super) struct MaintenanceOutcome {
    pub backups: Vec<String>,
    pub purged: Vec<String>,
    pub retention_errors: Vec<String>,
    pub route_outcome: ApplyOutcome,
    pub snapshot_err: Option<snapshot::SnapshotError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StateDelta {
    Changed,
    Unchanged,
}

pub(super) fn run_post_apply(
    ctx: &PostApply<'_>,
    base_state: &State,
    delta: StateDelta,
) -> Result<MaintenanceOutcome, StateError> {
    let (backups, backup_updates) =
        backup::run_due(ctx.desired, base_state, ctx.backups_dir, ctx.now);

    let (purged, retention_errors, removed_retired, removed_backups) = if ctx.should_cleanup {
        let mut retention_state = base_state.clone();
        let cleanup = retention::cleanup(
            ctx.retention,
            ctx.dirs,
            ctx.backups_dir,
            ctx.live_names,
            &mut retention_state,
            if ctx.manage_systemd {
                retention::Runtime::Managed
            } else {
                retention::Runtime::FilesOnly
            },
            ctx.projects,
        );
        let removed_retired: Vec<String> = base_state
            .retired
            .keys()
            .filter(|name| !retention_state.retired.contains_key(*name))
            .cloned()
            .collect();
        let removed_backups: Vec<String> = base_state
            .backups
            .keys()
            .filter(|name| !retention_state.backups.contains_key(*name))
            .cloned()
            .collect();
        (
            cleanup.purged,
            cleanup.errors,
            removed_retired,
            removed_backups,
        )
    } else {
        (Vec::new(), Vec::new(), Vec::new(), Vec::new())
    };

    let mut generation = base_state.generation;
    let mut snapshot_payload = None;
    if !backup_updates.is_empty() || !removed_retired.is_empty() || !removed_backups.is_empty() {
        ctx.store.update(ctx.state_path, |state| {
            for (name, at) in backup_updates {
                state.backups.insert(name, at);
            }
            for name in removed_retired {
                state.retired.remove(&name);
            }
            for name in removed_backups {
                state.backups.remove(&name);
            }
            generation = state.generation;
            snapshot_payload = Some(state.snapshot());
            Ok::<(), StateError>(())
        })?;
    } else if delta == StateDelta::Changed || !ctx.snapshot_path.exists() {
        snapshot_payload = Some(base_state.snapshot());
    }

    let route_outcome = apply_routes_if_changed(
        ctx.applied_publication,
        ctx.helper_socket,
        ctx.routes,
        ctx.pages_key,
        generation.max(1),
    );
    let snapshot_err =
        snapshot_payload.and_then(|snap| snapshot::write(ctx.snapshot_path, &snap).err());

    Ok(MaintenanceOutcome {
        backups,
        purged,
        retention_errors,
        route_outcome,
        snapshot_err,
    })
}

fn apply_routes_if_changed(
    applied: &Mutex<Option<crate::runtime::branding::NginxPublication>>,
    socket: &Path,
    routes: &[Route],
    pages_key: &str,
    generation: u64,
) -> ApplyOutcome {
    let desired = crate::runtime::branding::NginxPublication {
        routes: routes.to_vec(),
        pages_key: pages_key.to_string(),
    };
    let Ok(mut guard) = applied.lock() else {
        return HelperClient::at(socket.to_path_buf()).send(routes, generation);
    };
    if guard.as_ref() == Some(&desired) {
        return ApplyOutcome::Applied;
    }
    let outcome = HelperClient::at(socket.to_path_buf()).send(routes, generation);
    if outcome == ApplyOutcome::Applied {
        *guard = Some(desired);
    }
    outcome
}

pub(super) fn plan_routes(
    desired: &DesiredState,
    fleet: &Fleet,
    ports: &platform_domain::port::Ports,
    suffix: &str,
) -> Result<(Vec<Route>, Vec<String>), platform_domain::route::RouteError> {
    let routes = platform_domain::route::build(desired, &fleet.routes, ports, suffix)?;
    Ok((routes, Vec::new()))
}

pub(super) fn revision_for<'a>(
    app: &platform_domain::App,
    fleet: &'a crate::runtime::projects::Fleet,
    fallback: &'a str,
) -> &'a str {
    fleet
        .revisions
        .get(&app.name)
        .map_or(fallback, String::as_str)
}

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error(transparent)]
    Spec(#[from] crate::runtime::spec_file::SpecError),
    #[error(transparent)]
    Merge(#[from] crate::runtime::projects::MergeError),
    #[error(transparent)]
    Parse(#[from] platform_domain::ParseError),
    #[error(transparent)]
    Ports(#[from] crate::runtime::PortError),
    #[error(transparent)]
    Install(#[from] crate::runtime::install::InstallError),
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    Snapshot(#[from] snapshot::SnapshotError),
    #[error(transparent)]
    Routes(#[from] platform_domain::route::RouteError),
    #[error(transparent)]
    RegistryAuth(#[from] crate::runtime::registry_auth::AuthError),
}
