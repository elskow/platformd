//! Operator commands: the things the console asks for by name — tick now,
//! retry a workload, restore its units. Each runs a bounded piece of work and
//! returns its own answer; the daemon loop in `super` never calls these.

use super::{Reconcile, TickError};
use platform_core::Name;
use platform_runtime::activation::{Activation, Systemd};
use platform_runtime::config::Config;
use platform_runtime::install::InstallDirs;
use std::path::Path;

const NODE: Systemd = Systemd;

pub fn tick_now(config: &Config, home: &Path) -> Result<super::report::TickSummary, TickError> {
    let report = Reconcile::new(config.clone(), home.to_path_buf(), false).tick()?;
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
        routes_applied: report.route_outcome
            == Some(platform_runtime::helper::ApplyOutcome::Applied),
        routes_error: match &report.route_outcome {
            Some(platform_runtime::helper::ApplyOutcome::Applied) | None => None,
            Some(outcome) => Some(format!("{outcome:?}")),
        },
    })
}

pub fn retry(config: &Config, home: &Path, name: &Name) -> Result<bool, TickError> {
    let _ = NODE.reset_failed(name);
    let report = Reconcile::new(config.clone(), home.to_path_buf(), false).tick()?;
    Ok(report
        .transitions
        .iter()
        .any(|transition| &transition.name == name && transition.to.is_some()))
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
        platform_runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
    if restored.is_empty() {
        return Err(format!("last-good directory for {name} is empty"));
    }
    if config.manage_systemd {
        let _ = NODE.daemon_reload();
    }
    Ok(restored)
}
