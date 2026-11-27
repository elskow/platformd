use crate::context::Api;
use crate::handler::auth::nav_for;
use crate::handler::extract::operator_csrf;
use crate::state::State;
use crate::transport::{Request, Response};
use crate::views::Dashboard;
use askama::Template;

pub fn start(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, "start")
}

pub fn stop(api: &Api, request: &Request, name: &str) -> Response {
    operate(api, request, name, "stop")
}

fn operate(api: &Api, request: &Request, name: &str, action: &str) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let unit = format!("deployment-{name}.target");
    let members = deployment_members(api, name);
    let armed = action == "start";
    let (notice, error) = match crate::reconcile::activation::control_deployment(&unit, action) {
        Ok(()) => match arm_sockets(&members, armed) {
            Ok(()) => {
                let recorded = record_stop(api, name, !armed);
                match recorded {
                    Ok(()) => (
                        Some(match action {
                            "start" => format!("Started deployment {name}."),
                            _ => format!("Stopped deployment {name}."),
                        }),
                        None,
                    ),
                    Err(e) => (None, Some(format!("{name}: {e}"))),
                }
            }
            Err(e) => (None, Some(format!("{name}: {e}"))),
        },
        Err(e) => (None, Some(format!("{name}: {e}"))),
    };
    let state = match State::load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let lastgood = crate::install::InstallDirs::under_home(&api.home);
    let view = Dashboard::build(
        nav_for(&current, "dashboard"),
        &state,
        &lastgood.lastgood,
        current.account.can_operate(),
        notice,
        error,
    );
    match view.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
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
