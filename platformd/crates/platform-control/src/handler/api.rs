use crate::auth::Role;
use crate::context::Api;
use crate::handler::{nav_for, require_api, session};
use crate::reconcile::commands::retry;
use crate::transport::{Request, Response};
use askama::Template;
use platform_core::Name;

pub fn api_routes(request: &Request, api: &Api) -> Response {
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
    if request.path.starts_with("/api/") {
        return Response::error(404, "not found");
    }
    not_found_page(api, request)
}

fn not_found_page(api: &Api, request: &Request) -> Response {
    let nav = match session(api, request) {
        Some(current) => nav_for(&current, ""),
        None => crate::views::Nav {
            viewer: None,
            viewer_initial: String::new(),
            csrf: String::new(),
            active: "",
            can_administer: false,
            can_audit: false,
            can_operate: false,
        },
    };
    let page = crate::views::NotFoundPage::build(nav, request.path.clone());
    match page.render() {
        Ok(html) => Response {
            status: 404,
            content_type: "text/html; charset=utf-8",
            body: html,
            headers: vec![("Cache-Control".into(), "no-cache".into())],
        },
        Err(e) => Response::server_error(e),
    }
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
        None => Response::error(404, &format!("unknown component {name}")),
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
