use crate::runtime::activation::{Activation, DeploymentAction, OperationError};
use crate::runtime::workloads::state::State;
use crate::trace::Trace;
use platform_domain::{App, DesiredState, Kind, Lifecycle, Name};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepMode {
    Enabled,
    Disabled,
}

#[derive(Debug, Clone)]
pub struct InstalledUnit {
    pub name: Name,
    pub kind: Kind,
    pub deployment: Option<String>,
    pub always_on: bool,
}

pub fn heal(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &State,
    sleep: SleepMode,
) -> Vec<OperationError> {
    let mut errors = Vec::new();
    let deployed: Vec<&App> = desired.deployed().collect();
    let needed = super::sleep::needed_services(&deployed, state, sleep);

    let mut to_start = Vec::new();
    let mut to_thaw = Vec::new();
    for app in platform_domain::deployment::start_order(&deployed) {
        if app
            .deployment_name()
            .is_some_and(|group| state.stopped_deployments.contains(group))
        {
            continue;
        }
        let always_on_web =
            app.kind == Kind::Web && (sleep == SleepMode::Disabled || app.always_on);
        let needed_service = app.kind == Kind::Service && needed.contains(app.name.as_str());
        if !always_on_web && !needed_service {
            continue;
        }
        let lifecycle = state.workloads.get(app.name.as_str()).map(|w| w.lifecycle);
        match lifecycle {
            Some(Lifecycle::Frozen) => to_thaw.push(app.name.clone()),
            Some(Lifecycle::Running | Lifecycle::Failed | Lifecycle::Waking) => {}
            Some(Lifecycle::Asleep | Lifecycle::Stopped | Lifecycle::Unconfigured) | None => {
                to_start.push(app.name.clone());
            }
        }
    }
    for name in to_thaw {
        if let Err(source) = node.thaw_unit(&name) {
            errors.push(OperationError {
                target: name.to_string(),
                source,
            });
        }
    }
    for (name, source) in node.start_units(&to_start) {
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
                trace
                    .step(format!("start {}", app.name), || node.start_unit(&app.name))
                    .map_err(failed(app.name.to_string()))?;
            }
            trace
                .step(format!("target {unit}"), || {
                    node.control_deployment(&unit, action)
                })
                .map_err(failed(name.to_string()))
        }
        DeploymentAction::Stop => {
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
    installed: &[InstalledUnit],
    stopped: &BTreeSet<String>,
) -> Vec<OperationError> {
    activate_with_running(
        node,
        installed,
        stopped,
        &BTreeSet::new(),
        SleepMode::Enabled,
    )
}

pub fn activate_with_running(
    node: &dyn Activation,
    installed: &[InstalledUnit],
    stopped: &BTreeSet<String>,
    running_before: &BTreeSet<Name>,
    sleep: SleepMode,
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

    let mut ordered: Vec<&InstalledUnit> = installed.iter().collect();
    ordered.sort_by_key(|unit| unit.kind == Kind::Web);
    for unit in ordered {
        if unit
            .deployment
            .as_deref()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let _ = node.cleanup_legacy(&unit.name);
        let auto_sleeps = unit.kind == Kind::Web && sleep == SleepMode::Enabled && !unit.always_on;
        let outcome = if auto_sleeps {
            if running_before.contains(&unit.name) {
                node.restart_unit(&unit.name)
            } else {
                Ok(())
            }
        } else if unit.kind == Kind::Job && !running_before.contains(&unit.name) {
            Ok(())
        } else {
            node.restart_unit(&unit.name)
        };
        if let Err(source) = outcome {
            errors.push(OperationError {
                target: unit.name.to_string(),
                source,
            });
        }
    }
    errors
}

pub fn warm_up(node: &dyn Activation, app: &App, port: u16) -> String {
    let budget = std::time::Duration::from_secs(app.cold_start_budget.secs_value());
    match node.probe_health(port, &app.health_path, budget) {
        Ok(elapsed) => format!("{} ready in {}ms", app.name, elapsed.as_millis()),
        Err(e) => format!("{} did not warm up: {e}", app.name),
    }
}
