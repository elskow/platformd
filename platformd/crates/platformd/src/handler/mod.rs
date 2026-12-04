pub(crate) mod api;
pub(crate) mod api_routes;
pub(crate) use actions::{declared_apps, load_plans, run_backup};
pub(crate) mod actions;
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
pub mod users;
pub(crate) mod web_routes;

use crate::context::Api;
use crate::transport::{Request, Response};

pub use auth::{
    require_api, require_api_write, require_page, require_page_csrf, session, verify_csrf,
};

/// A routed handler's outcome: the response, or the denial a guard prepared.
pub(crate) type Guarded = Result<Response, Response>;
/// What a routed handler sees: the request, the validated session (the
/// middleware inserted it), and the captured path segment.
pub(crate) struct Ctx<'a> {
    pub api: &'a Api,
    pub request: &'a Request,
    capture: Option<&'a str>,
    session: Option<crate::context::Session>,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(
        api: &'a Api,
        request: &'a Request,
        capture: Option<&'a str>,
        session: Option<crate::context::Session>,
    ) -> Self {
        Ctx {
            api,
            request,
            capture,
            session,
        }
    }

    /// The actor the route's guard validated. `Err` is an internal invariant
    /// violation, never an authorization decision.
    pub(crate) fn session(&self) -> Result<&crate::context::Session, Response> {
        self.session
            .as_ref()
            .ok_or_else(|| Response::error(500, "route is not guarded"))
    }

    pub(crate) fn param(&self) -> Result<&'a str, Response> {
        self.capture
            .ok_or_else(|| Response::error(500, "route capture missing"))
    }
}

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
