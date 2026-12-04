use crate::context::Api;
use crate::transport::{Request, Response};
use platform_domain::Name;

#[derive(serde::Deserialize)]
struct GroupBody {
    deployment: String,
    apps: Vec<String>,
}

pub(super) fn group_api(api: &Api, request: &Request, actor: &str) -> Response {
    let body: GroupBody = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    match super::apps::move_apps(api, actor, &body.deployment, &body.apps) {
        Ok((deployment, moved)) => Response::json(
            200,
            serde_json::json!({ "deployment": deployment, "moved": moved }).to_string(),
        ),
        Err(error) => Response::error(400, &error),
    }
}

#[derive(serde::Deserialize)]
struct RoleBody {
    role: String,
}

pub(super) fn detail_api(
    raw_name: &str,
    api: &Api,
    can_operate: super::apps::CanOperate,
) -> Response {
    if let Err(e) = Name::new(raw_name) {
        return Response::error(400, &e.to_string());
    }
    match super::apps::DetailView::load(api, raw_name, can_operate) {
        Some(view) => Response::json(200, view.to_json()),
        None => Response::error(404, &format!("unknown app {raw_name}")),
    }
}

pub(super) fn dashboard_api(api: &Api) -> Response {
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let mine = crate::views::Dashboard::build(
        crate::views::Nav::default(),
        &state,
        crate::views::Operate::No,
        None,
        None,
    );
    let history = crate::history::History::load(&api.history_path());
    let mut metrics = crate::runtime::metrics::read();
    metrics.nginx = crate::runtime::metrics::fetch_nginx_status(api.nginx_status());
    let summary = crate::views::summarise(
        &state,
        &history,
        metrics.nginx,
        metrics.memory,
        metrics.load,
        metrics.uptime,
    );
    let unmanaged = crate::handler::actions::declared_names(api).map_or_default(|names| {
        crate::runtime::install::unmanaged_units(&api.install_dirs(), &names)
    });
    Response::json(
        200,
        serde_json::json!({
            "summary": summary,
            "attention": mine.attention,
            "attention_total": mine.attention_total,
            "unmanaged": unmanaged,
        })
        .to_string(),
    )
}

pub(super) fn users_api(api: &Api) -> Response {
    let Ok(guard) = api.auth.read() else {
        return Response::server_error("auth state poisoned");
    };
    let users: Vec<_> = guard
        .accounts
        .iter()
        .map(|account| {
            serde_json::json!({
                "username": account.username,
                "role": account.role.as_str(),
                "created_at": account.created_at,
                "disabled": account.disabled,
            })
        })
        .collect();
    Response::json(
        200,
        serde_json::json!({
            "users": users,
            "roles": crate::auth::Role::ALL.iter().map(|r| r.as_str()).collect::<Vec<_>>(),
        })
        .to_string(),
    )
}

pub(super) fn registries_api(api: &Api) -> Response {
    let path = api.registry_auth_path();
    let hosts: Vec<String> = match crate::runtime::registry_auth::load(&path) {
        Ok(file) => file.hosts().iter().map(ToString::to_string).collect(),
        Err(crate::runtime::registry_auth::AuthError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            Vec::new()
        }
        Err(e) => return Response::server_error(e),
    };
    Response::json(200, serde_json::json!({ "hosts": hosts }).to_string())
}

pub(super) fn traces_api(api: &Api) -> Response {
    Response::json(
        200,
        serde_json::to_string(&api.traces()).unwrap_or_else(|_| "[]".to_string()),
    )
}

pub(super) fn audit_api(api: &Api) -> Response {
    let entries: Vec<_> = match api.auth.read() {
        Ok(guard) => guard
            .audit
            .recent(200)
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "at": entry.at,
                    "actor": entry.actor,
                    "action": entry.action,
                    "failed": entry.action.starts_with("failed"),
                    "subject": entry.subject,
                    "detail": entry.detail,
                })
            })
            .collect(),
        Err(_) => return Response::server_error("auth state poisoned"),
    };
    Response::json(200, serde_json::json!({ "entries": entries }).to_string())
}

pub(super) fn user_action_api(
    api: &Api,
    current: &crate::context::Session,
    name: &str,
    action: &str,
    request: &Request,
) -> Response {
    use crate::auth::Role;
    match action {
        "role" => {
            let body: RoleBody = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            let role = match body.role.parse::<Role>() {
                Ok(role) => role,
                Err(e) => return Response::error(400, &e.to_string()),
            };
            if current.account.username == name {
                return Response::error(400, "You cannot change your own role.");
            }
            match super::users::set_user_role(api, current, name, role) {
                Ok(()) => Response::json(
                    200,
                    serde_json::json!({ "username": name, "role": role.as_str() }).to_string(),
                ),
                Err(error) => Response::error(400, &error),
            }
        }
        "toggle" => {
            if current.account.username == name {
                return Response::error(400, "You cannot disable yourself.");
            }
            match super::users::toggle_user(api, current, name) {
                Ok(disabled) => Response::json(
                    200,
                    serde_json::json!({ "username": name, "disabled": disabled }).to_string(),
                ),
                Err(error) => Response::error(400, &error),
            }
        }
        "password" => {
            #[derive(serde::Deserialize)]
            struct Body {
                password: String,
            }
            let body: Body = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            match super::users::set_user_password(api, current, name, &body.password) {
                Ok(()) => Response::json(200, serde_json::json!({ "username": name }).to_string()),
                Err(error) => Response::error(400, &error),
            }
        }
        _ => Response::error(404, "not found"),
    }
}

pub(super) fn session_api(current: &crate::context::Session) -> Response {
    let body = serde_json::json!({
        "user": current.account.username,
        "role": current.account.role.as_str(),
        "csrf": current.csrf,
        "can_operate": current.account.can_operate(),
        "can_administer": current.account.can_administer_users(),
    });
    Response::json(200, body.to_string())
}

pub(super) fn reconcile_api(api: &Api) -> Response {
    match crate::reconcile::Reconcile::for_api(api).tick_now() {
        Ok(summary) => Response::json(200, summary.to_json()),
        Err(e) => Response::server_error(e),
    }
}

pub(super) fn list_apps(api: &Api) -> Response {
    match api.store.load(&api.state_path()) {
        Ok(state) => Response::json(200, state.snapshot().to_json()),
        Err(e) => Response::server_error(e),
    }
}

pub(super) fn console_apps(api: &Api) -> Response {
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let lastgood = api.install_dirs().lastgood;
    let apps = match api.parsed_spec() {
        Ok(apps) => apps,
        Err(message) => return Response::error(500, &message),
    };
    Response::json(
        200,
        super::api_view::view_apps(apps.as_ref(), &state, &api.config.dns.suffix, &lastgood)
            .to_json(),
    )
}

pub(super) fn retry_api(raw_name: &str, api: &Api) -> Response {
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => return Response::error(400, &e.to_string()),
    };
    match crate::reconcile::Reconcile::for_api(api).retry(&name) {
        Ok(retried) => {
            let body = serde_json::json!({ "retried": retried, "name": name.as_str() });
            Response::json(200, body.to_string())
        }
        Err(e) => Response::server_error(e),
    }
}
