use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::runtime::activation::DeploymentAction;
use crate::runtime::workloads::StateError;
use crate::transport::{Request, Response};

pub(crate) fn count_archives(root: &std::path::Path, name: &str) -> usize {
    std::fs::read_dir(root.join(name)).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "gz"))
            .count()
    })
}

pub fn start(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Start)
}

pub fn stop(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Stop)
}

fn operate(api: &Api, request: &Request, name: &str, action: DeploymentAction) -> Response {
    let _current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let target = crate::handler::safe_next(request, crate::urls::APPS);
    let declared = deployment_members(api, name);
    let members: Vec<&platform_domain::App> = declared.iter().collect();
    let node = crate::runtime::activation::Systemd;
    let mut trace = crate::trace::Trace::begin(
        format!("deployment {} {name}", action.as_systemctl()),
        crate::unix_now(),
    );
    let outcome =
        crate::runtime::workloads::control_deployment(&node, name, &members, action, &mut trace)
            .map_err(|e| e.to_string())
            .and_then(|()| record_stop(api, name, action));
    let _ = trace.step("refresh", || {
        crate::reconcile::Reconcile::for_api(api).refresh_status()
    });
    api.record_trace(if outcome.is_ok() {
        trace.finish()
    } else {
        trace.finish_failed()
    });
    let notice = match action {
        DeploymentAction::Start => format!("Started deployment {name}."),
        DeploymentAction::Stop => format!("Stopped deployment {name}."),
    };
    match outcome {
        Ok(()) => Response::redirect(&crate::urls::with_flash(&target, Some(&notice), None)),
        Err(e) => Response::redirect(&crate::urls::with_flash(
            &target,
            None,
            Some(&format!("{name}: {e}")),
        )),
    }
}

/// The deployment's members, from the declared spec: the state file records no
/// `links`, and the ordering depends on them.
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

pub fn target(request: &Request) -> Option<(String, &'static str)> {
    let rest = request.path.strip_prefix("/deployments/")?;
    let (name, action) = rest.rsplit_once('/')?;
    let name = platform_domain::Name::new(name).ok()?;
    match action {
        "start" => Some((name.to_string(), "start")),
        "stop" => Some((name.to_string(), "stop")),
        _ => None,
    }
}
