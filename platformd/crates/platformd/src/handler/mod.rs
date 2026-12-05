pub(crate) mod api;
pub(crate) mod api_routes;
pub(crate) use actions::{declared_apps, load_plans, run_backup};
pub(crate) mod actions;
pub(crate) mod api_apps;
pub(crate) mod api_auth;
pub(crate) mod api_auth_pages;
pub(crate) mod api_spec;
pub mod appform;
pub mod apps;
pub mod auth;
pub mod deploy_wizard;
pub mod deployments;
pub mod form;
pub(crate) mod http;
pub mod images;
pub mod palette;
pub mod registries;
pub mod urls;
pub mod users;
pub(crate) mod web_routes;

use crate::context::Api;
use crate::transport::{Request, Response};

pub(crate) fn page(api: &Api, request: &Request) -> Response {
    match crate::handler::auth::require_page(api, request, crate::auth::Role::Owner) {
        Ok(_) => spa_shell(),
        Err(response) => response,
    }
}

pub use auth::{require_api_write, session};

pub(crate) fn safe_next(request: &Request, fallback: &str) -> String {
    let raw = request
        .form("next")
        .or_else(|| request.query_value("next").map(str::to_string))
        .unwrap_or_else(|| fallback.to_string());
    let clean = raw.starts_with('/')
        && !raw.starts_with("//")
        && !raw.contains('\\')
        && raw.bytes().all(|byte| byte > 0x20 && byte < 0x7f);
    if clean {
        raw
    } else {
        fallback.to_string()
    }
}

pub(crate) fn spa_shell() -> Response {
    Response {
        status: 200,
        content_type: "text/html; charset=utf-8",
        body: crate::views::assets::index().to_string(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}
