pub(crate) mod api;
pub(crate) use router::{declared_apps, load_plans, run_backup};
pub(crate) mod api_apps;
pub(crate) mod api_auth;
pub(crate) mod api_auth_pages;
mod api_view;
pub mod apps;
pub mod audit;
pub mod auth;
pub mod deploy_wizard;
pub mod deployments;
pub mod images;
pub mod palette;
pub mod registries;
pub mod router;
pub(crate) mod routing;
pub mod users;

use crate::transport::{Request, Response};

pub use auth::{
    require_api, require_api_write, require_page, require_page_csrf, session, verify_csrf,
};
pub use router::route;

/// A routed handler's outcome: the response, or the denial a guard prepared.
pub(crate) type Guarded = Result<Response, Response>;

/// Flatten a guarded handler for the dispatcher.
pub(crate) fn settle(outcome: Guarded) -> Response {
    match outcome {
        Ok(response) => response,
        Err(denial) => denial,
    }
}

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
        body: crate::assets::index().to_string(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}
