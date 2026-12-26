use crate::runtime::activation::{Activation, DeploymentAction, OperationError};
use crate::runtime::workloads::state::State;
use crate::trace::Trace;
use platform_domain::{App, DesiredState, Kind, Name};
use std::collections::BTreeSet;

pub fn heal(node: &dyn Activation, desired: &DesiredState, state: &State) -> Vec<OperationError> {
    let mut errors = Vec::new();
    let deployed: Vec<&App> = desired.deployed().collect();
    let needed = super::sleep::needed_services(&deployed, state);

    let mut services = Vec::new();
    let mut sleeping = Vec::new();
    for app in platform_domain::deployment::start_order(&deployed) {
        if app
            .deployment_name()
            .is_some_and(|group| state.stopped_deployments.contains(group))
        {
            continue;
        }
        match app.kind {
            Kind::Job => {}
            Kind::Service => {
                let lifecycle = state.workloads.get(app.name.as_str()).map(|w| w.lifecycle);
                let skip = matches!(
                    lifecycle,
                    Some(
                        platform_domain::Lifecycle::Running
                            | platform_domain::Lifecycle::Failed
                            | platform_domain::Lifecycle::Waking
                    )
                );
                if needed.contains(app.name.as_str()) && !skip {
                    services.push(app.name.clone());
                }
            }
            Kind::Web => sleeping.push(app.name.clone()),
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
        if state.stopped_deployments.contains(&deployment) {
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

pub fn restart_deployment(
    node: &dyn Activation,
    members: &[&App],
    trace: &mut Trace,
) -> Result<(), OperationError> {
    let failed = |target: String| move |source| OperationError { target, source };
    for app in platform_domain::deployment::start_order(members) {
        if app.kind == Kind::Job {
            continue;
        }
        trace
            .step(format!("restart {}", app.name), || {
                node.restart_unit(&app.name)
            })
            .map_err(failed(app.name.to_string()))?;
    }
    Ok(())
}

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
            for app in platform_domain::deployment::start_order(members) {
                if app.kind.socket_activated() {
                    continue;
                }
                trace
                    .step(format!("start {}", app.name), || node.start_unit(&app.name))
                    .map_err(failed(app.name.to_string()))?;
            }

            for app in members {
                if app.kind.socket_activated() {
                    trace
                        .step(format!("arm {}", app.name), || {
                            node.enable_socket(&app.name)
                        })
                        .map_err(failed(app.name.to_string()))?;
                    trace
                        .step(format!("start {}", app.name), || node.start_unit(&app.name))
                        .map_err(failed(app.name.to_string()))?;
                }
            }

            trace
                .step(format!("target {unit}"), || {
                    node.control_deployment(&unit, action)
                })
                .map_err(failed(name.to_string()))
        }
        DeploymentAction::Stop => {
            for app in members {
                if app.kind.socket_activated() {
                    trace
                        .step(format!("disarm {}", app.name), || {
                            node.disable_socket(&app.name)
                        })
                        .map_err(failed(app.name.to_string()))?;
                }
            }
            for app in platform_domain::deployment::stop_order(members) {
                trace
                    .step(format!("stop {}", app.name), || node.stop_unit(&app.name))
                    .map_err(failed(app.name.to_string()))?;
            }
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
    activate_with_running(node, installed, stopped, &BTreeSet::new())
}

pub fn activate_with_running(
    node: &dyn Activation,
    installed: &[(Name, Kind, Option<String>)],
    stopped: &BTreeSet<String>,
    running_before: &BTreeSet<Name>,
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

    let mut ordered: Vec<&(Name, Kind, Option<String>)> = installed.iter().collect();
    ordered.sort_by_key(|(_, kind, _)| kind.socket_activated());
    for (name, kind, deployment) in ordered {
        if deployment
            .as_deref()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let outcome = if kind.socket_activated() {
            node.enable_socket(name).and_then(|()| {
                if running_before.contains(name) {
                    if node.bridge_is_active(name).unwrap_or(false) {
                        node.restart_bridge(name)
                    } else {
                        node.restart_unit(name)
                    }
                } else {
                    Ok(())
                }
            })
        } else if *kind == Kind::Job && !running_before.contains(name) {
            Ok(())
        } else {
            node.restart_unit(name)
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
