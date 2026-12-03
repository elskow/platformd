use super::{Reconcile, TickError};
use crate::runtime::activation::{Activation, Systemd};
use crate::runtime::config::Config;
use crate::runtime::install::InstallDirs;
use crate::runtime::workloads::Lifecycle;
use platform_domain::Name;
use std::path::Path;

const NODE: Systemd = Systemd;

pub fn tick_now(config: &Config, home: &Path) -> Result<super::report::TickSummary, TickError> {
    let report = Reconcile::new(config.clone(), home.to_path_buf()).tick()?;
    Ok(super::report::TickSummary {
        generation: report.generation,
        commit: report.commit,
        apps_seen: report.apps_seen,
        configured: report.configured,
        unconfigured: report
            .unconfigured
            .iter()
            .map(ToString::to_string)
            .collect(),
        routes: report.routes,
        transitioned: report
            .transitions
            .iter()
            .map(|transition| transition.name.to_string())
            .collect(),
        unmanaged: report.unmanaged.clone(),
        routes_applied: report.route_outcome == Some(crate::runtime::helper::ApplyOutcome::Applied),
        routes_error: match &report.route_outcome {
            Some(crate::runtime::helper::ApplyOutcome::Applied) | None => None,
            Some(outcome) => Some(format!("{outcome:?}")),
        },
    })
}

pub fn retry(config: &Config, home: &Path, name: &Name) -> Result<bool, TickError> {
    // Only touch systemd when this node is ours to manage; a test or a dry
    // configuration must not reset failed state on the host.
    if config.manage_systemd {
        let _ = NODE.reset_failed(name);
    }
    let report = Reconcile::new(config.clone(), home.to_path_buf()).tick()?;
    // Only an escape from `Failed` is a retry. A fresh state transitions every
    // workload out of `None`, and calling that "retried" tells the operator
    // something happened when nothing had failed.
    Ok(report
        .transitions
        .iter()
        .any(|t| &t.name == name && t.from == Some(Lifecycle::Failed) && t.to.is_some()))
}

pub fn restore_units(
    config: &Config,
    home: &Path,
    name: &Name,
) -> Result<Vec<std::path::PathBuf>, String> {
    let dirs = InstallDirs::under_home(home);
    if !dirs.lastgood_dir(name).is_dir() {
        return Err(format!("no last-good units recorded for {name}"));
    }
    let restored =
        crate::runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
    if restored.is_empty() {
        return Err(format!("last-good directory for {name} is empty"));
    }
    if config.manage_systemd {
        let _ = NODE.daemon_reload();
    }
    Ok(restored)
}
