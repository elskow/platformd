use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::auth::{
    account_page, account_password, login_page, login_submit, logout, nav_for, register_page,
    register_submit, require_api, require_page, setup_page, setup_submit, verify_csrf,
};
use crate::handler::{audit, registries, users, viewer};
use crate::reconcile::commands::retry;
use crate::transport::{Request, Response};
use crate::views::Dashboard;
use askama::Template;
use platform_core::Name;
use platform_runtime::workloads::StateError;

const HTMX: &str = include_str!("../../static/htmx-2.0.11.min.js");
const CONSOLE: &str = include_str!("../../static/console-v2.js");

fn static_routes(request: &Request) -> Option<Response> {
    let (body, cache) = match (request.method.as_str(), request.path.as_str()) {
        ("GET", crate::urls::STATIC_HTMX) => (HTMX, "public, max-age=31536000, immutable"),
        ("GET", crate::urls::STATIC_CONSOLE) => (CONSOLE, "no-cache"),
        _ => return None,
    };
    Some(Response {
        status: 200,
        content_type: "application/javascript; charset=utf-8",
        body: body.to_string(),
        headers: vec![("Cache-Control".to_string(), cache.to_string())],
    })
}

pub fn route(request: &Request, api: &Api) -> Response {
    if let Some(response) = static_routes(request) {
        return response;
    }
    if let Some(response) = auth_routes(request, api) {
        return response;
    }
    if let Some(response) = user_routes(request, api) {
        return response;
    }
    if let Some(response) = page_routes(request, api) {
        return response;
    }
    api_routes(request, api)
}

fn auth_routes(request: &Request, api: &Api) -> Option<Response> {
    Some(match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/auth/login") => login_page(api, request),
        ("POST", "/auth/login") => login_submit(api, request),
        ("GET", "/auth/setup") => setup_page(api, request),
        ("POST", "/auth/setup") => setup_submit(api, request),
        ("GET", "/auth/register") => register_page(api, request),
        ("POST", "/auth/register") => register_submit(api, request),
        ("POST", "/auth/logout") => logout(api, request),
        _ => return None,
    })
}

fn user_routes(request: &Request, api: &Api) -> Option<Response> {
    let path = request.path.as_str();
    if path == "/admin/audit" {
        return Some(match request.method.as_str() {
            "GET" => audit::page(api, request),
            _ => Response::error(405, "method not allowed"),
        });
    }
    if let Some(response) = registries_routes(request, api) {
        return Some(response);
    }
    if !path.starts_with("/admin/users") {
        return None;
    }
    if request.method == "GET" && (path == "/admin/users" || path == "/admin/users/") {
        return Some(users::page(api, request));
    }
    if request.method == "GET" {
        let rest = path.strip_prefix("/admin/users/")?;
        let (target, action) = rest.rsplit_once('/')?;
        if action == "delete" {
            return Some(users::delete_confirm(api, request, target));
        }
        return Some(Response::error(405, "method not allowed"));
    }
    if request.method != "POST" {
        return Some(Response::error(405, "method not allowed"));
    }
    if path == "/admin/users/create" {
        return Some(users::create(api, request));
    }
    let rest = path.strip_prefix("/admin/users/")?;
    let (target, action) = rest.rsplit_once('/')?;
    Some(match action {
        "role" => users::set_role(api, request, target),
        "toggle" => users::toggle(api, request, target),
        "delete" => users::delete(api, request, target),
        "password" => users::reset_password(api, request, target),
        _ => Response::error(404, "not found"),
    })
}

fn registries_routes(request: &Request, api: &Api) -> Option<Response> {
    let path = request.path.as_str();
    if path == "/admin/registries" || path == "/admin/registries/" {
        return Some(match request.method.as_str() {
            "GET" => registries::page(api, request),
            _ => Response::error(405, "method not allowed"),
        });
    }
    if path == "/admin/registries/add" {
        if request.method != "POST" {
            return Some(Response::error(405, "method not allowed"));
        }
        return Some(registries::add(api, request));
    }
    if path == "/admin/registries/remove" {
        if request.method != "POST" {
            return Some(Response::error(405, "method not allowed"));
        }
        return Some(registries::remove(api, request));
    }
    None
}

fn page_routes(request: &Request, api: &Api) -> Option<Response> {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/" | "/dashboard") => Some(dashboard(api, request, None, None)),
        ("GET", "/account") => Some(account_page(api, request)),
        ("GET", "/backups") => Some(backups_page(api, request, None, None)),
        ("GET", "/palette") => Some(crate::handler::palette::rows(api, request)),
        ("POST", "/account/password") => Some(account_password(api, request)),
        ("POST", "/images/resolve") => Some(crate::handler::images::resolve(api, request)),
        _ => apps_routes(request, api).or_else(|| workload_action(request, api)),
    }
}

fn apps_routes(request: &Request, api: &Api) -> Option<Response> {
    use crate::handler::apps;
    use crate::handler::deploy_wizard;
    let path = request.path.as_str();
    if let Some((name, action)) = crate::handler::deployments::target(request) {
        if request.method == "POST" {
            return Some(match action {
                "start" => crate::handler::deployments::start(api, request, &name),
                _ => crate::handler::deployments::stop(api, request, &name),
            });
        }
    }
    match (request.method.as_str(), path) {
        ("GET", "/apps") => Some(apps::page(api, request)),
        ("GET", "/apps/new") => Some(apps::new_form(api, request)),
        ("POST", "/apps/create") => Some(apps::create(api, request)),
        ("POST", "/apps/validate") => Some(apps::validate(api, request)),
        ("GET", "/deployments/new") => Some(deploy_wizard::new_form(api, request)),
        ("POST", "/deployments/create") => Some(deploy_wizard::create(api, request)),
        ("POST", "/deployments/members") => Some(deploy_wizard::refresh(api, request)),
        ("POST", "/deployments/validate") => Some(deploy_wizard::validate(api, request)),
        _ => {
            let rest = path.strip_prefix("/apps/")?;
            let (name, action) = rest.rsplit_once('/')?;
            let name = name.trim_end_matches('/');
            if name.is_empty() {
                return None;
            }
            match (request.method.as_str(), action) {
                ("GET", "edit") => Some(apps::edit_form(api, request, name)),
                ("POST", "update") => Some(apps::update(api, request, name)),
                ("POST", "delete") => Some(apps::delete(api, request, name)),
                ("GET", "delete") => Some(apps::delete_confirm(api, request, name)),
                ("GET", "env") => Some(apps::env_page(api, request, name)),
                ("POST", "env") => Some(apps::env_save(api, request, name)),
                _ => None,
            }
        }
    }
}

fn workload_action(request: &Request, api: &Api) -> Option<Response> {
    if request.method != "POST" {
        return None;
    }
    let path = request.path.as_str();
    if path == "/reconcile" {
        return Some(operate(
            api,
            request,
            |_| match crate::reconcile::commands::tick_now(&api.config, &api.home) {
                Ok(summary) => match summary.outcome_message() {
                    Ok(notice) => dashboard(api, request, Some(notice), None),
                    Err(error) => dashboard(api, request, None, Some(error)),
                },
                Err(e) => dashboard(api, request, None, Some(e.to_string())),
            },
        ));
    }
    let rest = path.strip_prefix("/workloads/")?;
    let (raw_name, action) = rest.rsplit_once('/')?;
    if action == "restore" {
        let name = raw_name.to_string();
        return Some(operate(api, request, move |_| {
            restore_workload(api, request, &name)
        }));
    }
    if action == "backup" {
        let name = raw_name.to_string();
        return Some(operate(api, request, move |_| {
            backup_now(api, request, &name)
        }));
    }
    if action != "retry" {
        return None;
    }
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => return Some(dashboard(api, request, None, Some(e.to_string()))),
    };
    Some(operate(api, request, move |_| {
        match retry(&api.config, &api.home, &name) {
            Ok(_) => dashboard(api, request, Some(format!("Retried {name}.")), None),
            Err(e) => dashboard(api, request, None, Some(e.to_string())),
        }
    }))
}

fn operate(api: &Api, request: &Request, handler: impl FnOnce(&Session) -> Response) -> Response {
    let actor = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    handler(&actor)
}

fn backups_page(
    api: &Api,
    request: &Request,
    notice: Option<String>,
    error: Option<String>,
) -> Response {
    let current = crate::session!(viewer(api, request));
    let plans = match load_plans(api) {
        Ok(plans) => plans,
        Err(e) => return Response::server_error(e),
    };
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let view = crate::views::BackupsPage::build(
        nav_for(&current, "backups"),
        &plans,
        &state,
        &api.home.join(&api.config.paths.backups),
        current.account.can_operate(),
        notice,
        error,
    );
    match view.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}

fn load_plans(api: &Api) -> Result<Vec<crate::backup::BackupPlan>, String> {
    let reconcile = crate::reconcile::Reconcile::new(api.config.clone(), api.home.clone());
    let desired = match reconcile.read_desired() {
        Ok(desired) => desired,
        Err(crate::reconcile::TickError::Git(platform_runtime::git::GitError::Io {
            source,
            ..
        })) if source.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    Ok(crate::backup::plans(
        desired.apps.iter().map(|checked| checked.app.clone()),
    ))
}

fn restore_workload(api: &Api, request: &Request, name: &str) -> Response {
    let parsed = match Name::new(name) {
        Ok(parsed) => parsed,
        Err(e) => return dashboard(api, request, None, Some(e.to_string())),
    };
    match crate::reconcile::commands::restore_units(&api.config, &api.home, &parsed) {
        Ok(files) => dashboard(
            api,
            request,
            Some(format!(
                "Restored {} unit files for {name} from last-good.",
                files.len()
            )),
            None,
        ),
        Err(e) => dashboard(api, request, None, Some(e)),
    }
}

fn backup_now(api: &Api, request: &Request, name: &str) -> Response {
    let plan = match load_plans(api) {
        Ok(plans) => match plans.into_iter().find(|plan| plan.name == name) {
            Some(plan) => plan,
            None => {
                return backups_page(
                    api,
                    request,
                    None,
                    Some(format!("{name} has no backup block")),
                )
            }
        },
        Err(e) => return backups_page(api, request, None, Some(e.to_string())),
    };
    let root = api.home.join(&api.config.paths.backups);
    let run = crate::backup::run(&plan, &root, crate::unix_now());
    match (run.archive, run.error) {
        (Some(archive), _) => {
            let stored = api.store.update(&api.state_path(), |state| {
                state.backups.insert(plan.name.clone(), crate::unix_now());
                Ok::<(), StateError>(())
            });
            if let Err(e) = stored {
                return backups_page(api, request, None, Some(e.to_string()));
            }
            backups_page(
                api,
                request,
                Some(format!(
                    "Backed up {} to {} ({} pruned).",
                    plan.name,
                    archive.display(),
                    run.pruned
                )),
                None,
            )
        }
        (None, Some(error)) => backups_page(api, request, None, Some(error)),
        (None, None) => backups_page(api, request, None, Some("nothing to do".into())),
    }
}

pub(crate) fn dashboard(
    api: &Api,
    request: &Request,
    notice: Option<String>,
    error: Option<String>,
) -> Response {
    let current = crate::session!(viewer(api, request));
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let lastgood = platform_runtime::install::InstallDirs::under_home(&api.home);
    let history_path = api.home.join(&api.config.paths.history);
    let history = crate::history::History::load(&history_path);
    let mut metrics = platform_runtime::metrics::read();
    metrics.nginx = platform_runtime::metrics::fetch_nginx_status(&api.config.paths.nginx_status);
    let summary = crate::views::summarise(
        &state,
        &history,
        metrics.nginx,
        metrics.memory,
        metrics.load,
        metrics.uptime,
    );
    let unmanaged = declared_names(api)
        .map(|names| platform_runtime::install::unmanaged_units(&lastgood, &names))
        .unwrap_or_default();
    let view = Dashboard::build(
        nav_for(&current, "dashboard"),
        &state,
        &lastgood.lastgood,
        current.account.can_operate(),
        notice,
        error,
    )
    .with_metrics(summary)
    .with_unmanaged(unmanaged);
    match view.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}

fn declared_names(api: &Api) -> Option<Vec<platform_core::Name>> {
    let repo = platform_runtime::repo::Repo::open(&api.config, &api.home).ok()?;
    let raw = repo.read().ok()?;
    let apps = platform_core::parse(&raw).ok()?;
    Some(apps.iter().map(|app| app.name.clone()).collect())
}

fn api_routes(request: &Request, api: &Api) -> Response {
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/api/reconcile") => with_role(request, api, Role::Operator, reconcile_api),
        ("GET", "/api/apps") => with_role(request, api, Role::Viewer, list_apps),
        _ => api_item_routes(request, api),
    }
}

fn api_item_routes(request: &Request, api: &Api) -> Response {
    if let Some(name) = retry_target(&request.path) {
        if request.method != "POST" {
            return Response::error(405, "method not allowed");
        }
        return with_role(request, api, Role::Operator, |api| retry_api(name, api));
    }
    if let Some(name) = detail_target(&request.path) {
        if request.method != "GET" {
            return Response::error(405, "method not allowed");
        }
        return with_role(request, api, Role::Viewer, |api| detail_api(name, api));
    }
    Response::error(404, "not found")
}

fn with_role(
    request: &Request,
    api: &Api,
    needed: Role,
    handler: impl FnOnce(&Api) -> Response,
) -> Response {
    if request.method == "POST" && !origin_allowed(request) {
        return Response::error(403, "bad origin");
    }
    match require_api(api, request, needed) {
        Ok(_) => handler(api),
        Err(response) => response,
    }
}

fn origin_allowed(request: &Request) -> bool {
    let Some(origin) = request.headers.get("origin") else {
        return true;
    };
    let Some(host) = request.headers.get("host") else {
        return false;
    };
    let origin = origin.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    origin == format!("http://{host}") || origin == format!("https://{host}")
}

fn detail_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")
        .filter(|rest| !rest.contains('/') && !rest.is_empty())
}

fn retry_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")
        .and_then(|rest| rest.strip_suffix("/retry"))
}

fn detail_api(raw_name: &str, api: &Api) -> Response {
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => return Response::error(400, &e.to_string()),
    };
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    match super::detail::Detail::find(&state, &name) {
        Some(detail) => Response::json(200, detail.with_logs(50).to_json()),
        None => Response::error(404, &format!("unknown workload {name}")),
    }
}

fn reconcile_api(api: &Api) -> Response {
    match crate::reconcile::commands::tick_now(&api.config, &api.home) {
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

fn retry_api(raw_name: &str, api: &Api) -> Response {
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => return Response::error(400, &e.to_string()),
    };
    match retry(&api.config, &api.home, &name) {
        Ok(retried) => {
            let body = serde_json::json!({ "retried": retried, "name": name.as_str() });
            Response::json(200, body.to_string())
        }
        Err(e) => Response::server_error(e),
    }
}
