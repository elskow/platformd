use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::runtime::activation::DeploymentAction;
use crate::runtime::workloads::StateError;
use crate::transport::{Request, Response};

pub fn start(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Start)
}

pub fn stop(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Stop)
}

fn operate(api: &Api, request: &Request, name: &str, action: DeploymentAction) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let target = crate::handler::safe_next(request, crate::handler::urls::APPS);
    let notice = match action {
        DeploymentAction::Start => format!("Started deployment {name}."),
        DeploymentAction::Stop => format!("Stopped deployment {name}."),
    };
    match act(api, &current.account.username, name, action) {
        Ok(()) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            Some(&notice),
            None,
        )),
        Err(e) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&format!("{name}: {e}")),
        )),
    }
}

pub(crate) fn act(
    api: &Api,
    actor: &str,
    name: &str,
    action: DeploymentAction,
) -> Result<(), String> {
    platform_domain::Name::new(name).map_err(|e| e.to_string())?;
    let declared = deployment_members(api, name);
    if declared.is_empty() {
        return Err(format!("unknown deployment {name}"));
    }
    let members: Vec<&platform_domain::App> = declared.iter().collect();
    let node = crate::runtime::activation::Systemd;
    let mut trace = crate::trace::Trace::begin(
        format!("deployment {} {name}", action.as_systemctl()),
        crate::unix_now(),
    );
    let controlled = if api.config.manage_systemd {
        crate::runtime::workloads::control_deployment(&node, name, &members, action, &mut trace)
            .map_err(|e| e.to_string())
    } else {
        Ok(())
    };
    let outcome = match controlled {
        Ok(()) => {
            let recorded = record_stop(api, name, action);
            if recorded.is_ok() {
                let verb = match action {
                    DeploymentAction::Start => "started deployment",
                    DeploymentAction::Stop => "stopped deployment",
                };
                crate::handler::apps::audit_record(api, actor, verb, name, None);
            }
            recorded
        }
        Err(err) => Err(err),
    };
    let _ = trace.step("refresh", || {
        crate::reconcile::Reconcile::for_api(api).refresh_status()
    });
    api.record_trace(if outcome.is_ok() {
        trace.finish()
    } else {
        trace.finish_failed()
    });
    api.notify_state();
    outcome
}

fn deployment_members(api: &Api, name: &str) -> Vec<platform_domain::App> {
    crate::handler::declared_apps(api)
        .unwrap_or_default()
        .into_iter()
        .filter(|app| app.deployment_name() == Some(name))
        .collect()
}

fn record_stop(api: &Api, name: &str, action: DeploymentAction) -> Result<(), String> {
    let stopped = matches!(action, DeploymentAction::Stop);
    let path = api.state_path();
    api.store
        .update(&path, |state| {
            if stopped {
                state.stopped_deployments.insert(name.to_string());
            } else {
                state.stopped_deployments.remove(name);
            }
            Ok::<(), StateError>(())
        })
        .map_err(|e| e.to_string())
}

pub(crate) fn restart(api: &Api, actor: &str, name: &str) -> Result<(), String> {
    platform_domain::Name::new(name).map_err(|e| e.to_string())?;
    let declared = deployment_members(api, name);
    if declared.is_empty() {
        return Err(format!("unknown deployment {name}"));
    }
    let members: Vec<&platform_domain::App> = declared.iter().collect();
    let node = crate::runtime::activation::Systemd;
    let mut trace =
        crate::trace::Trace::begin(format!("deployment restart {name}"), crate::unix_now());
    let outcome = crate::runtime::workloads::restart_deployment(&node, &members, &mut trace)
        .map_err(|e| e.to_string());
    if outcome.is_ok() {
        crate::handler::apps::audit_record(api, actor, "restarted deployment", name, None);
    }
    let _ = trace.step("refresh", || {
        crate::reconcile::Reconcile::for_api(api).refresh_status()
    });
    api.record_trace(if outcome.is_ok() {
        trace.finish()
    } else {
        trace.finish_failed()
    });
    api.notify_state();
    outcome
}

pub(crate) fn restart_workload(api: &Api, actor: &str, raw_name: &str) -> Result<(), String> {
    use crate::runtime::activation::Activation;
    let name = platform_domain::Name::new(raw_name).map_err(|e| e.to_string())?;
    let declared = crate::handler::declared_apps(api).unwrap_or_default();
    if !declared.iter().any(|app| app.name == name) {
        return Err(format!("unknown app {raw_name}"));
    }
    let node = crate::runtime::activation::Systemd;
    let _ = node.reset_failed(&name);
    node.restart_unit(&name).map_err(|e| e.to_string())?;
    crate::handler::apps::audit_record(api, actor, "restarted app", name.as_str(), None);
    let _ = crate::reconcile::Reconcile::for_api(api).refresh_status();
    api.notify_state();
    Ok(())
}
