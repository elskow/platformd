use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::{with_role, with_session};
use crate::transport::{Request, Response};
use platform_domain::Name;

pub(crate) fn api_routes(request: &Request, api: &Api) -> Response {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/auth/mode") => super::api_auth_pages::mode(request, api),
        ("POST", "/api/auth/login") => super::api_auth_pages::login(request, api),
        ("POST", "/api/auth/setup") => super::api_auth_pages::setup(request, api),
        ("POST", "/api/auth/register") => super::api_auth_pages::register(request, api),
        ("POST", "/api/auth/logout") => super::auth::logout_api(api, request),
        ("POST", "/api/reconcile") => {
            with_session(request, api, Role::Operator, |api, _| reconcile_api(api))
        }
        ("GET", "/api/session") => with_session(request, api, Role::Viewer, |api, current| {
            api.interest.touch();
            session_api(current)
        }),
        ("GET", "/api/palette") => super::api_apps::palette(request, api),
        ("GET", "/api/backups") => super::api_apps::backups(request, api),
        ("GET", "/api/snapshot") => with_role(request, api, Role::Viewer, list_apps),
        ("GET", "/api/dashboard") => with_role(request, api, Role::Viewer, dashboard_api),
        ("GET", "/api/users") => with_role(request, api, Role::Owner, users_api),
        ("GET", "/api/registries") => with_role(request, api, Role::Owner, registries_api),
        ("GET", "/api/audit") => with_role(request, api, Role::Owner, audit_api),
        ("GET", "/api/trace") => with_role(request, api, Role::Operator, traces_api),
        ("GET", "/api/deployments/new") => super::api_apps::deploy_form(request, api),
        ("POST", "/api/deployments") => super::api_apps::create_deployment(request, api),
        ("GET", "/api/apps") => with_role(request, api, Role::Viewer, console_apps),
        ("POST", "/api/apps/group") => {
            with_session(request, api, Role::Operator, |api, current| {
                group_api(api, request, &current.account.username)
            })
        }
        _ => api_item_routes(request, api),
    }
}

#[derive(serde::Deserialize)]
struct GroupBody {
    deployment: String,
    apps: Vec<String>,
}

fn group_api(api: &Api, request: &Request, actor: &str) -> Response {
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
struct CreateUserBody {
    username: String,
    password: String,
}

#[derive(serde::Deserialize)]
struct RoleBody {
    role: String,
}

#[derive(serde::Deserialize)]
struct RegistryBody {
    host: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    verify: bool,
}

fn user_api_target(path: &str) -> Option<(&str, &'static str)> {
    let rest = path.strip_prefix("/api/users/")?;
    let (name, action) = rest.rsplit_once('/')?;
    if name.is_empty() {
        return None;
    }
    match action {
        "role" => Some((name, "role")),
        "toggle" => Some((name, "toggle")),
        "password" => Some((name, "password")),
        _ => None,
    }
}

fn api_item_routes(request: &Request, api: &Api) -> Response {
    if request.path == "/api/users" && request.method == "POST" {
        return with_session(request, api, Role::Owner, |api, current| {
            let body: CreateUserBody = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            match super::users::create_user(api, current, &body.username, &body.password) {
                Ok(username) => {
                    Response::json(201, serde_json::json!({ "username": username }).to_string())
                }
                Err(error) => Response::error(400, &error),
            }
        });
    }
    if request.path == "/api/registries" && request.method == "POST" {
        return with_session(request, api, Role::Owner, |api, current| {
            let body: RegistryBody = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            match super::registries::add_credentials(
                api,
                current,
                &body.host,
                &body.username,
                &body.password,
                if body.verify {
                    super::registries::Verify::Yes
                } else {
                    super::registries::Verify::No
                },
            ) {
                Ok(host) => Response::json(200, serde_json::json!({ "host": host }).to_string()),
                Err(error) => Response::error(400, &error),
            }
        });
    }
    if request.path == "/api/registries/remove" && request.method == "POST" {
        return with_session(request, api, Role::Owner, |api, current| {
            #[derive(serde::Deserialize)]
            struct Body {
                host: String,
            }
            let body: Body = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            match super::registries::remove_credentials(api, current, &body.host) {
                Ok(host) => Response::json(200, serde_json::json!({ "host": host }).to_string()),
                Err(error) => Response::error(400, &error),
            }
        });
    }
    if let Some((name, action)) = user_api_target(&request.path) {
        if request.method != "POST" {
            return Response::error(405, "method not allowed");
        }
        return with_session(request, api, Role::Owner, |api, current| {
            user_action_api(api, current, name, action, request)
        });
    }
    if let Some((name, action)) = super::api_apps::deployment_action_target(&request.path) {
        if request.method != "POST" {
            return Response::error(405, "method not allowed");
        }
        return with_session(request, api, Role::Operator, |api, _| {
            super::api_apps::deployment_action_api(api, name, action)
        });
    }
    if let Some(name) = retry_api_target(&request.path) {
        if request.method != "POST" {
            return Response::error(405, "method not allowed");
        }
        return with_role(request, api, Role::Operator, |api| retry_api(name, api));
    }
    if let Some(response) = crate::handler::api_apps::items(request, api) {
        return response;
    }
    if let Some(name) = detail_target(&request.path) {
        if request.method != "GET" {
            return Response::error(405, "method not allowed");
        }
        return with_session(request, api, Role::Viewer, |api, current| {
            let can_operate = if current.account.can_operate() {
                super::apps::CanOperate::Yes
            } else {
                super::apps::CanOperate::No
            };
            detail_api(name, api, can_operate)
        });
    }
    if request.path.starts_with("/api/") {
        return Response::error(404, "not found");
    }
    not_found_page(api, request)
}

pub(crate) fn not_found_page(_api: &Api, request: &Request) -> Response {
    let _ = request;
    Response {
        status: 404,
        content_type: "text/html; charset=utf-8",
        body: crate::assets::index().to_string(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}

fn detail_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")
        .filter(|rest| !rest.contains('/') && !rest.is_empty())
}

fn retry_api_target(path: &str) -> Option<&str> {
    ["/api/workloads/", "/api/apps/"].iter().find_map(|prefix| {
        path.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix("/retry"))
            .filter(|name| !name.is_empty() && !name.contains('/'))
    })
}

fn detail_api(raw_name: &str, api: &Api, can_operate: super::apps::CanOperate) -> Response {
    if let Err(e) = Name::new(raw_name) {
        return Response::error(400, &e.to_string());
    }
    match super::apps::DetailView::load(api, raw_name, can_operate) {
        Some(view) => Response::json(200, view.to_json()),
        None => Response::error(404, &format!("unknown app {raw_name}")),
    }
}

fn dashboard_api(api: &Api) -> Response {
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
    let unmanaged = crate::handler::router::declared_names(api).map_or_default(|names| {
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

fn users_api(api: &Api) -> Response {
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

fn registries_api(api: &Api) -> Response {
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

fn traces_api(api: &Api) -> Response {
    Response::json(
        200,
        serde_json::to_string(&api.traces()).unwrap_or_else(|_| "[]".to_string()),
    )
}

fn audit_api(api: &Api) -> Response {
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

fn user_action_api(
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

fn session_api(current: &crate::context::Session) -> Response {
    let body = serde_json::json!({
        "user": current.account.username,
        "role": current.account.role.as_str(),
        "csrf": current.csrf,
        "can_operate": current.account.can_operate(),
        "can_administer": current.account.can_administer_users(),
    });
    Response::json(200, body.to_string())
}

fn reconcile_api(api: &Api) -> Response {
    match crate::reconcile::Reconcile::for_api(api).tick_now() {
        Ok(summary) => Response::json(200, summary.to_json()),
        Err(e) => Response::server_error(e),
    }
}

fn list_apps(api: &Api) -> Response {
    match api.store.load(&api.state_path()) {
        Ok(state) => Response::json(200, state.snapshot().to_json()),
        Err(e) => Response::server_error(e),
    }
}

fn console_apps(api: &Api) -> Response {
    // The console polls this: it is what keeps the observation cadence hot.
    api.interest.touch();
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let lastgood = api.install_dirs().lastgood;
    let Some(apps) = api.parsed_spec() else {
        // Unreadable or unparsable: reproduce the exact error the view reports.
        let raw = api.repo().and_then(|repo| repo.read()).unwrap_or_default();
        return match super::api_view::view(&raw, &state, &api.config.dns.suffix, &lastgood) {
            Ok(view) => Response::json(200, view.to_json()),
            Err(e) => Response::error(500, &format!("apps.yaml does not parse: {e}")),
        };
    };
    Response::json(
        200,
        super::api_view::view_apps(&apps, &state, &api.config.dns.suffix, &lastgood).to_json(),
    )
}

fn retry_api(raw_name: &str, api: &Api) -> Response {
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
