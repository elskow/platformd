use crate::runtime::activation::{Activation, DeploymentAction, OperationError};
use crate::trace::Trace;
use platform_domain::{App, DesiredState, Kind, Name};
use std::collections::BTreeSet;

pub fn heal(
    node: &dyn Activation,
    desired: &DesiredState,
    stopped: &BTreeSet<String>,
) -> Vec<OperationError> {
    let mut errors = Vec::new();
    let deployed: Vec<&App> = desired.deployed().collect();
    // One start per kind, not per workload: the batch runs as a single systemd
    // transaction, so `After=` still brings providers up before dependents
    // while the tick costs two spawns instead of one per workload.
    let mut services = Vec::new();
    let mut sleeping = Vec::new();
    for app in platform_domain::deployment::start_order(&deployed) {
        if app
            .deployment_name()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        match app.kind {
            Kind::Job => {}
            kind if kind.sleeps() => sleeping.push(app.name.clone()),
            _ => services.push(app.name.clone()),
        }
    }
    for (name, source) in node.start_units(&services) {
        errors.push(OperationError {
            target: name.to_string(),
            source,
        });
    }
    for (name, source) in node.ensure_sockets(&sleeping) {
        errors.push(OperationError {
            target: name.to_string(),
            source,
        });
    }
    let mut targets = Vec::new();
    let grouped: Vec<App> = desired.deployed().cloned().collect();
    for deployment in platform_domain::deployment::groups(&grouped).into_keys() {
        if stopped.contains(&deployment) {
            continue;
        }
        targets.push(deployment);
    }
    for (deployment, source) in node.start_deployments(&targets) {
        errors.push(OperationError {
            target: deployment,
            source,
        });
    }
    errors
}

/// Start or stop every member of a deployment in dependency order.
///
/// `links` say who needs whom. Starting is providers-first; stopping is the
/// reverse, so an application goes down while its database and queue are still
/// answering, and never the other way round. A socket is disarmed before any
/// member stops — a listening socket would restart the app the moment anything
/// knocked, against a database that is already gone.
pub fn control_deployment(
    node: &dyn Activation,
    name: &str,
    members: &[&App],
    action: DeploymentAction,
    trace: &mut Trace,
) -> Result<(), OperationError> {
    let unit = format!("deployment-{name}.target");
    let failed = |target: String| move |source| OperationError { target, source };

    match action {
        DeploymentAction::Start => {
            // 1. Providers first. Sleeping members are lazy: they wake on traffic.
            for app in platform_domain::deployment::start_order(members) {
                if app.kind.sleeps() {
                    continue;
                }
                trace
                    .step(format!("start {}", app.name), || node.start_unit(&app.name))
                    .map_err(failed(app.name.to_string()))?;
            }
            // 2. Arm traffic only once the dependencies are up.
            for app in members {
                if app.kind.sleeps() {
                    trace
                        .step(format!("arm {}", app.name), || {
                            node.enable_socket(&app.name)
                        })
                        .map_err(failed(app.name.to_string()))?;
                }
            }
            // 3. Re-assert the target so systemd owns the whole group.
            trace
                .step(format!("target {unit}"), || {
                    node.control_deployment(&unit, action)
                })
                .map_err(failed(name.to_string()))
        }
        DeploymentAction::Stop => {
            // 1. Stop accepting traffic before anything goes down.
            for app in members {
                if app.kind.sleeps() {
                    trace
                        .step(format!("disarm {}", app.name), || {
                            node.disable_socket(&app.name)
                        })
                        .map_err(failed(app.name.to_string()))?;
                }
            }
            // 2. Dependents first: the application, then what it depends on.
            for app in platform_domain::deployment::stop_order(members) {
                trace
                    .step(format!("stop {}", app.name), || node.stop_unit(&app.name))
                    .map_err(failed(app.name.to_string()))?;
            }
            // 3. Sweep whatever is still `PartOf` the target.
            trace
                .step(format!("target {unit}"), || {
                    node.control_deployment(&unit, action)
                })
                .map_err(failed(name.to_string()))
        }
    }
}

pub fn activate(
    node: &dyn Activation,
    installed: &[(Name, Kind, Option<String>)],
    stopped: &BTreeSet<String>,
) -> Vec<OperationError> {
    let mut errors = Vec::new();
    if installed.is_empty() {
        return errors;
    }
    if let Err(source) = node.daemon_reload() {
        errors.push(OperationError {
            target: "daemon-reload".into(),
            source,
        });
        return errors;
    }
    if let Err(source) = node.ensure_network() {
        errors.push(OperationError {
            target: "network".into(),
            source,
        });
    }
    // Always-on members first: each start is its own transaction, so this is the
    // only ordering available for a changed subset. The target transaction orders
    // the rest through the units' `After=`.
    let mut ordered: Vec<&(Name, Kind, Option<String>)> = installed.iter().collect();
    ordered.sort_by_key(|(_, kind, _)| kind.sleeps());
    for (name, kind, deployment) in ordered {
        if deployment
            .as_deref()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let outcome = if kind.sleeps() {
            node.enable_socket(name)
        } else {
            node.start_unit(name)
        };
        if let Err(source) = outcome {
            errors.push(OperationError {
                target: name.to_string(),
                source,
            });
        }
    }
    errors
}

#[derive(Debug)]
pub enum BridgeRefresh {
    Restarted(Name),
    Failed(OperationError),
}

pub fn refresh_bridges(node: &dyn Activation, changed: &[Name]) -> Vec<BridgeRefresh> {
    let mut out = Vec::new();
    for name in changed {
        match node.bridge_is_active(name) {
            Ok(true) => match node.restart_bridge(name) {
                Ok(()) => out.push(BridgeRefresh::Restarted(name.clone())),
                Err(source) => out.push(BridgeRefresh::Failed(OperationError {
                    target: name.to_string(),
                    source,
                })),
            },
            Ok(false) => {}
            Err(source) => out.push(BridgeRefresh::Failed(OperationError {
                target: name.to_string(),
                source,
            })),
        }
    }
    out
}

pub fn warm_up(node: &dyn Activation, app: &App) -> String {
    let budget = std::time::Duration::from_secs(app.cold_start_budget.secs_value());
    match node.probe_health(app.port.container(), &app.health_path, budget) {
        Ok(elapsed) => format!("{} ready in {}ms", app.name, elapsed.as_millis()),
        Err(e) => format!("{} did not warm up: {e}", app.name),
    }
}
