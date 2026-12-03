use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::auth::{
    login_page, login_submit, logout, register_page, register_submit, require_page, setup_page,
    setup_submit, verify_csrf,
};
use crate::handler::{audit, registries, users};
use crate::runtime::workloads::StateError;
use crate::transport::{Request, Response};
use platform_domain::Name;
use std::fmt::Write as _;

fn static_routes(request: &Request) -> Option<Response> {
    if request.method != "GET" {
        return None;
    }
    let path = request.path.as_str();
    if let Some(asset) = crate::assets::get(path) {
        return Some(Response {
            status: 200,
            content_type: asset.content_type,
            body: asset.body.to_string(),
            headers: vec![(
                "Cache-Control".to_string(),
                "public, max-age=31536000, immutable".to_string(),
            )],
        });
    }
    None
}

pub fn route(request: &Request, api: &Api) -> Response {
    if request.path == "/v2" || request.path.starts_with("/v2/") {
        return Response::error(404, "not found");
    }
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
    super::api::api_routes(request, api)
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
    if request.method == "POST" && request.path == "/images/resolve" {
        return Some(crate::handler::images::resolve(api, request));
    }
    if request.method != "GET" {
        return apps_routes(request, api).or_else(|| workload_action(request, api));
    }
    let shell = || Some(crate::handler::spa_shell());
    let path = request.path.as_str();
    let gate = |needed: Role| match require_page(api, request, needed) {
        Ok(_) => shell(),
        Err(response) => Some(response),
    };
    match path {
        "/" | "/dashboard" | "/backups" | "/apps" | "/deployments/new" | "/palette" => {
            gate(Role::Viewer)
        }
        "/admin/audit" | "/admin/users" | "/admin/users/" | "/admin/registries"
        | "/admin/registries/" => gate(Role::Owner),
        _ => {
            if let Some(response) = apps_routes(request, api) {
                return Some(response);
            }
            let rest = path.strip_prefix("/apps/")?;
            let (name, action) = rest.rsplit_once('/')?;
            if !matches!(action, "edit" | "delete" | "env" | "restore") || name.is_empty() {
                return None;
            }
            gate(Role::Operator)
        }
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
    if request.method == "GET" {
        let detail = path
            .strip_prefix("/apps/")
            .filter(|rest| !rest.is_empty() && !rest.contains('/'));
        if let Some(name) = detail {
            return Some(apps::detail(api, request, name));
        }
    }
    match (request.method.as_str(), path) {
        ("POST", crate::urls::APPS_GROUP) => Some(apps::group(api, request)),
        ("POST", "/apps/validate") => Some(apps::validate(api, request)),
        ("POST", "/deployments/create") => Some(deploy_wizard::create(api, request)),
        ("POST", "/deployments/validate") => Some(deploy_wizard::validate(api, request)),
        _ => {
            let rest = path.strip_prefix("/apps/")?;
            let (name, action) = rest.rsplit_once('/')?;
            let name = name.trim_end_matches('/');
            if name.is_empty() {
                return None;
            }
            match (request.method.as_str(), action) {
                ("POST", "update") => Some(apps::update(api, request, name)),
                ("POST", "delete") => Some(apps::delete(api, request, name)),
                ("POST", "env") => Some(apps::env_save(api, request, name)),
                ("GET", "logs") => Some(apps::logs(api, request, name)),
                ("POST", "restore") => Some(operate(api, request, move |_| {
                    restore_workload(api, request, name)
                })),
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
    Some(operate(api, request, move |_| {
        retry_workload(api, request, raw_name)
    }))
}

fn retry_workload(api: &Api, request: &Request, raw_name: &str) -> Response {
    let target = crate::handler::safe_next(request, &crate::urls::app_detail(raw_name));
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => {
            return Response::redirect(&crate::urls::with_flash(
                &target,
                None,
                Some(&e.to_string()),
            ))
        }
    };
    match crate::reconcile::Reconcile::for_api(api).retry(&name) {
        Ok(true) => Response::redirect(&crate::urls::with_flash(
            &target,
            Some(&format!("Retrying {name}.")),
            None,
        )),
        Ok(false) => Response::redirect(&crate::urls::with_flash(
            &target,
            None,
            Some(&format!("{name} is not failed; nothing to retry.")),
        )),
        Err(e) => Response::redirect(&crate::urls::with_flash(
            &target,
            None,
            Some(&e.to_string()),
        )),
    }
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

pub(crate) fn load_plans(api: &Api) -> Result<Vec<crate::backup::BackupPlan>, String> {
    let reconcile = crate::reconcile::Reconcile::for_api(api);
    let desired = match reconcile.read_desired() {
        Ok(desired) => desired,
        Err(crate::reconcile::TickError::Git(crate::runtime::git::GitError::Io {
            source, ..
        })) if source.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    Ok(crate::backup::plans(
        desired.apps.iter().map(|checked| checked.app.clone()),
    ))
}

fn restore_workload(api: &Api, request: &Request, name: &str) -> Response {
    let target = crate::handler::safe_next(request, &crate::urls::app_detail(name));
    let parsed = match Name::new(name) {
        Ok(parsed) => parsed,
        Err(e) => {
            return Response::redirect(&crate::urls::with_flash(
                &target,
                None,
                Some(&e.to_string()),
            ))
        }
    };
    match crate::reconcile::Reconcile::for_api(api).restore_units(&parsed) {
        Ok(_) => Response::redirect(&crate::urls::with_flash(
            &target,
            Some(&format!("Restored {name} from its last good units.")),
            None,
        )),
        Err(e) => Response::redirect(&crate::urls::with_flash(&target, None, Some(&e))),
    }
}

pub(crate) fn run_backup(api: &Api, name: &str) -> Result<String, String> {
    let plan = load_plans(api)?
        .into_iter()
        .find(|plan| plan.name == name)
        .ok_or_else(|| format!("{name} has no backup block."))?;
    let root = api.backups_root();
    let run = crate::backup::run(
        &plan,
        &root,
        crate::unix_now(),
        &crate::adapters::podman::Podman,
    );
    match (run.archive, run.error) {
        (Some(_), _) => {
            api.store
                .update(&api.state_path(), |state| {
                    state.backups.insert(plan.name.clone(), crate::unix_now());
                    Ok::<(), StateError>(())
                })
                .map_err(|e| e.to_string())?;
            let mut notice = format!("Backed up {}.", plan.name);
            if run.pruned > 0 {
                let plural = if run.pruned == 1 { "" } else { "s" };
                let _ = write!(notice, " {} old archive{plural} removed.", run.pruned);
            }
            Ok(notice)
        }
        (None, Some(error)) => Err(error),
        (None, None) => Err("nothing to do".to_string()),
    }
}

fn backup_now(api: &Api, request: &Request, name: &str) -> Response {
    let target = crate::handler::safe_next(request, crate::urls::BACKUPS);
    match run_backup(api, name) {
        Ok(notice) => Response::redirect(&crate::urls::with_flash(&target, Some(&notice), None)),
        Err(error) => Response::redirect(&crate::urls::with_flash(&target, None, Some(&error))),
    }
}

pub(crate) fn declared_apps(api: &Api) -> Option<Vec<platform_domain::App>> {
    let repo = api.repo().ok()?;
    let raw = repo.read().ok()?;
    platform_domain::parse(&raw).ok()
}

pub(crate) fn declared_names(api: &Api) -> Option<Vec<platform_domain::Name>> {
    let repo = api.repo().ok()?;
    let raw = repo.read().ok()?;
    let apps = platform_domain::parse(&raw).ok()?;
    Some(apps.iter().map(|app| app.name.clone()).collect())
}
