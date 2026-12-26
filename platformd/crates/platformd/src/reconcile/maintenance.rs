use crate::runtime::backup;
use crate::runtime::config::Retention;
use crate::runtime::helper::{ApplyOutcome, HelperClient};
use crate::runtime::install::InstallDirs;
use crate::runtime::retention;
use crate::runtime::snapshot;
use crate::runtime::workloads::{State, StateError, StateStore};
use platform_domain::{DesiredState, Name, Route};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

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

pub(super) fn run_post_apply(
    ctx: &PostApply<'_>,
    base_state: &State,
    state_changed: bool,
) -> Result<MaintenanceOutcome, StateError> {
    let mut scratch = base_state.clone();
    let backups = backup::run_due(ctx.desired, &mut scratch, ctx.backups_dir, ctx.now);
    let backup_updates: Vec<(String, u64)> = scratch
        .backups
        .iter()
        .filter(|(k, v)| base_state.backups.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), *v))
        .collect();

    let (purged, retention_errors, retired_changed, new_retired, new_backups) =
        if ctx.should_cleanup {
            let mut retention_state = scratch.clone();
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
            );
            let changed = retention_state.retired != scratch.retired
                || retention_state.backups != scratch.backups;
            (
                cleanup.purged,
                cleanup.errors,
                changed,
                retention_state.retired,
                retention_state.backups,
            )
        } else {
            (
                Vec::new(),
                Vec::new(),
                false,
                BTreeMap::new(),
                BTreeMap::new(),
            )
        };

    let mut generation = base_state.generation;
    let mut snapshot_payload = None;
    if !backup_updates.is_empty() || retired_changed {
        let _ = ctx.store.update(ctx.state_path, |state| {
            for (name, at) in backup_updates {
                state.backups.insert(name, at);
            }
            if retired_changed {
                state.retired = new_retired;
                for name in state.backups.keys().cloned().collect::<Vec<_>>() {
                    if !new_backups.contains_key(&name) {
                        state.backups.remove(&name);
                    }
                }
            }
            generation = state.generation;
            snapshot_payload = Some(state.snapshot());
            Ok::<(), StateError>(())
        });
    } else if state_changed || !ctx.snapshot_path.exists() {
        snapshot_payload = Some(base_state.snapshot());
    }

    let route_outcome = apply_routes_if_changed(ctx.helper_socket, ctx.routes, generation);
    let snapshot_err = snapshot_payload
        .and_then(|snap| snapshot::write(ctx.snapshot_path, &snap).err());

    Ok(MaintenanceOutcome {
        backups,
        purged,
        retention_errors,
        route_outcome,
        snapshot_err,
    })
}

fn apply_routes_if_changed(socket: &Path, routes: &[Route], generation: u64) -> ApplyOutcome {
    static APPLIED: LazyLock<Mutex<BTreeMap<PathBuf, Vec<Route>>>> =
        LazyLock::new(|| Mutex::new(BTreeMap::new()));
    if let Ok(guard) = APPLIED.lock() {
        if guard.get(socket).is_some_and(|prev| prev == routes) {
            return ApplyOutcome::Applied;
        }
    }
    let outcome = HelperClient::at(socket.to_path_buf()).send(routes, generation);
    if outcome == ApplyOutcome::Applied {
        if let Ok(mut guard) = APPLIED.lock() {
            guard.insert(socket.to_path_buf(), routes.to_vec());
        }
    }
    outcome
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
