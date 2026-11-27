use crate::context::Api;
use crate::handler::extract::operator_csrf;
use crate::state::State;
use crate::transport::{Request, Response};

pub fn start(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, "start")
}

pub fn stop(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, "stop")
}

fn operate(api: &Api, request: &Request, name: &str, action: &str) -> Response {
    let _current = crate::session!(operator_csrf(api, request));
    let unit = format!("deployment-{name}.target");
    let members = deployment_members(api, name);
    let started = action == "start";
    // Arming a socket stops its bridge first, and a member carries
    // PartOf=deployment-NAME.target, so a stop while the target is up tears the
    // whole deployment down. Order matters: arm, then start.
    let (notice, error) = if started {
        match arm_sockets(&members, true).and_then(|()| {
            crate::reconcile::activation::control_deployment(&unit, action)
                .map_err(|e| e.to_string())
        }) {
            Ok(()) => match record_stop(api, name, false) {
                Ok(()) => (Some(format!("Started deployment {name}.")), None),
                Err(e) => (None, Some(format!("{name}: {e}"))),
            },
            Err(e) => (None, Some(format!("{name}: {e}"))),
        }
    } else {
        match crate::reconcile::activation::control_deployment(&unit, action)
            .map_err(|e| e.to_string())
            .and_then(|()| arm_sockets(&members, false))
        {
            Ok(()) => match record_stop(api, name, true) {
                Ok(()) => (Some(format!("Stopped deployment {name}.")), None),
                Err(e) => (None, Some(format!("{name}: {e}"))),
            },
            Err(e) => (None, Some(format!("{name}: {e}"))),
        }
    };
    let mut loaded = State::load(&api.state_path());
    if loaded.is_ok() {
        // systemd has already changed; fold the new unit states in before rendering.
        let _ = crate::reconcile::Reconcile::new(api.config.clone(), api.home.clone(), false)
            .refresh_status();
        loaded = State::load(&api.state_path());
    }
    if let Err(e) = loaded {
        return Response::server_error(e);
    }
    crate::handler::router::dashboard(api, request, notice, error)
}

fn deployment_members(api: &Api, name: &str) -> Vec<platform_core::Name> {
    let Ok(state) = State::load(&api.state_path()) else {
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
            Ok(())
        })
        .map_err(|e| e.to_string())
}

fn arm_sockets(members: &[platform_core::Name], armed: bool) -> Result<(), String> {
    for member in members {
        let outcome = if armed {
            crate::reconcile::activation::enable_socket(member)
        } else {
            crate::reconcile::activation::disable_socket(member)
        };
        outcome.map_err(|e| format!("{member}: {e}"))?;
    }
    Ok(())
}

pub fn target(request: &Request) -> Option<(String, &'static str)> {
    let rest = request.path.strip_prefix("/deployments/")?;
    let (name, action) = rest.rsplit_once('/')?;
    match action {
        "start" => Some((name.to_string(), "start")),
        "stop" => Some((name.to_string(), "stop")),
        _ => None,
    }
}
