use super::*;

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
    let current = crate::session!(operator(api, request));
    if verify_csrf(api, request, &current).is_err() {
        return Response::error(403, "invalid session, try again");
    }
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
