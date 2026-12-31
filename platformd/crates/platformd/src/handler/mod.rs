pub(crate) mod api;
pub(crate) mod api_routes;
pub(crate) use actions::{declared_apps, run_backup};
pub(crate) mod actions;
pub(crate) mod api_apps;
pub(crate) mod api_auth;
pub(crate) mod api_auth_pages;
pub(crate) mod api_spec;
pub mod appform;
pub mod apps;
pub mod auth;
pub(crate) mod branding;
pub mod deploy_wizard;
pub mod deployments;
pub mod form;
pub(crate) mod github;
pub(crate) mod github_webhook;
pub(crate) mod http;
pub mod images;
pub mod palette;
pub(crate) mod projects;
pub mod registries;
pub(crate) mod routes;
pub(crate) mod settings;
pub(crate) mod sse;
pub(crate) mod terminal;
pub mod urls;
pub mod users;
pub(crate) mod web_routes;

use crate::context::Api;
use crate::transport::{RequestInfo, Response};

pub(crate) fn page(api: &Api, request: &impl RequestInfo) -> Response {
    match auth::require_page_access(api, request, auth::Role::Owner) {
        Ok(()) => spa_shell(),
        Err(response) => response,
    }
}

pub use auth::{require_api_write, session};

pub(crate) fn safe_next(request: &impl RequestInfo, fallback: &str) -> String {
    let raw = request
        .form_value_cow("next")
        .or_else(|| request.query_value_cow("next"))
        .unwrap_or(std::borrow::Cow::Borrowed(fallback));
    let clean = raw.starts_with('/')
        && !raw.starts_with("//")
        && !raw.contains('\\')
        && raw.bytes().all(|byte| byte > 0x20 && byte < 0x7f);
    if clean {
        raw.into_owned()
    } else {
        fallback.to_string()
    }
}

pub(crate) fn spa_shell() -> Response {
    spa_shell_with_status(200)
}

pub(crate) fn spa_shell_with_status(status: u16) -> Response {
    Response {
        status,
        content_type: "text/html; charset=utf-8",
        body: crate::views::assets::index().into(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}

pub(crate) fn landing_shell() -> Response {
    Response {
        status: 200,
        content_type: "text/html; charset=utf-8",
        body: crate::views::assets::landing().into(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}

pub(crate) fn project_error(error: &platform_domain::ProjectError) -> Response {
    use platform_domain::ProjectError;
    let field = match error {
        ProjectError::BadRepo(_) => "repo",
        ProjectError::BadBranch { .. } => "branch",
        ProjectError::BadPath { .. } => "path",
        ProjectError::BadComponentOverride { .. } => "components",
        ProjectError::BadQuotaMib { .. }
        | ProjectError::BadQuotaApps { .. }
        | ProjectError::QuotaExceedsBudget { .. }
        | ProjectError::QuotaExceedsSlots { .. } => "quota",
        ProjectError::DuplicateRoute { .. } => "host",
        ProjectError::DuplicateName { .. }
        | ProjectError::NameCollision { .. }
        | ProjectError::PrefixCollision { .. }
        | ProjectError::DuplicateSource { .. }
        | ProjectError::TooManyProjects
        | ProjectError::UnknownRoute { .. }
        | ProjectError::DuplicateRouteApp { .. }
        | ProjectError::NonWebRoute { .. } => "name",
    };
    let fields = std::collections::BTreeMap::from([(field.to_string(), error.to_string())]);
    Response::error_with_fields(400, &error.to_string(), &fields)
}
