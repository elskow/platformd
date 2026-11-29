use crate::context::Api;
use crate::handler::extract::operator_csrf;
use crate::transport::{Request, Response};
use platform_runtime::activation::DeploymentAction;
use platform_runtime::workloads::StateError;

pub fn start(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Start)
}

pub fn stop(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, DeploymentAction::Stop)
}

fn operate(api: &Api, request: &Request, name: &str, action: DeploymentAction) -> Response {
    let _current = crate::session!(operator_csrf(api, request));
    let members = deployment_members(api, name);
    let node = platform_runtime::activation::Systemd;
    let outcome = platform_runtime::workloads::control_deployment(&node, name, &members, action)
        .map_err(|e| e.to_string())
        .and_then(|()| record_stop(api, name, matches!(action, DeploymentAction::Stop)));
    let (notice, error) = match outcome {
        Ok(()) => (
            Some(match action {
                DeploymentAction::Start => {
                    format!("Started deployment {name}.")
                }
                DeploymentAction::Stop => {
                    format!("Stopped deployment {name}.")
                }
            }),
            None,
        ),
        Err(e) => (None, Some(format!("{name}: {e}"))),
    };
    let mut loaded = api.store.load(&api.state_path());
    if loaded.is_ok() {
        let _ =
            crate::reconcile::Reconcile::new(api.config.clone(), api.home.clone()).refresh_status();
        loaded = api.store.load(&api.state_path());
    }
    if let Err(e) = loaded {
        return Response::server_error(e);
    }
    crate::handler::router::dashboard(api, request, notice, error)
}

fn deployment_members(api: &Api, name: &str) -> Vec<platform_core::Name> {
    let Ok(state) = api.store.load(&api.state_path()) else {
        return Vec::new();
    };
    state
        .workloads
        .iter()
        .filter(|(_, workload)| workload.deployment.as_deref() == Some(name))
        .filter_map(|(name, workload)| {
            (workload.kind.sleeps())
                .then(|| platform_core::Name::new(name.clone()).ok())
                .flatten()
        })
        .collect()
}

fn record_stop(api: &Api, name: &str, stopped: bool) -> Result<(), String> {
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
    let name = platform_core::Name::new(name).ok()?;
    match action {
        "start" => Some((name.to_string(), "start")),
        "stop" => Some((name.to_string(), "stop")),
        _ => None,
    }
}
