use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};

use super::form_from_request;
pub(crate) const FIELDS: [&str; 15] = [
    "name",
    "kind",
    "health",
    "deployment",
    "links",
    "profile",
    "port",
    "health_path",
    "image",
    "mem",
    "cpu",
    "idle_timeout",
    "cold_start_budget",
    "backup_hour",
    "backup_keep",
];

pub fn validate(api: &Api, request: &Request) -> Response {
    let _current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };

    let field = request.form("field").unwrap_or_default();
    if !FIELDS.contains(&field.as_str()) {
        return Response::error(400, "unknown field");
    }

    let mut errors = match form_from_request(request).to_app() {
        Ok(_) => return Response::text(String::new()),
        Err(errors) => errors.into_map(),
    };

    Response::text(errors.remove(&field).unwrap_or_default())
}
