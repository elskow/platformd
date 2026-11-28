use crate::activation as systemd;
use platform_core::{App, DesiredState, Kind};
use std::collections::BTreeSet;

/// Activation is not drift-checked the way unit files are: a workload whose
/// unit is active while its container is down, or whose socket was left
/// unarmed, stays down across ticks with no error. Everything declared and
/// not deliberately stopped belongs up, so re-assert it each tick.
///
/// The stopped deployments are passed in as data and failures are returned, so
/// this stays independent of platformd's state file and report.
pub fn heal(
    desired: &DesiredState,
    stopped: &BTreeSet<String>,
    manage_systemd: bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    if !manage_systemd {
        return errors;
    }
    for app in desired.deployed() {
        if app
            .deployment_name()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let activation = if app.kind.sleeps() {
            systemd::ensure_socket(&app.name)
        } else if app.kind == Kind::Job {
            Ok(())
        } else {
            systemd::start_unit(&app.name)
        };
        if let Err(e) = activation {
            errors.push(format!("{}: {e}", app.name));
        }
    }
    // A target that is down while its members run makes Stop a no-op and
    // leaves the card's own control out of sync, so re-assert it as well.
    // Sleeping members are not in the target, so this never drags a bridge
    // in without a socket fd.
    let deployed: Vec<App> = desired.deployed().cloned().collect();
    for deployment in platform_core::deployment::groups(&deployed).into_keys() {
        if stopped.contains(&deployment) {
            continue;
        }
        let unit = format!("deployment-{deployment}.target");
        if let Err(e) = systemd::control_deployment(&unit, "start") {
            errors.push(format!("{deployment}: {e}"));
        }
    }
    errors
}
