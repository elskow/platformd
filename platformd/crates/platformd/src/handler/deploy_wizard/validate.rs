use super::decode::{gather_form, BATCH_CAP};
use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};

pub fn validate(api: &Api, request: &Request) -> Response {
    let _current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let submitted = request.form_map();
    let field = submitted.get("field").cloned().unwrap_or_default();
    let Some((index, inner)) = parse_indexed_field(&field) else {
        return Response::error(400, "unknown field");
    };
    let deployment = submitted.get("deployment").cloned().unwrap_or_default();
    let form = gather_form(&submitted, &format!("members[{index}]"), &deployment);
    let mut errors = match form.to_app() {
        Ok(_) => return Response::text(String::new()),
        Err(errors) => errors.into_map(),
    };
    Response::text(errors.remove(inner).unwrap_or_default())
}

fn parse_indexed_field(raw: &str) -> Option<(usize, &str)> {
    let rest = raw.strip_prefix("members[")?;
    let (index, rest) = rest.split_once("][")?;
    let inner = rest.strip_suffix(']')?;
    let index: usize = index.parse().ok()?;
    if index >= BATCH_CAP || !crate::handler::apps::validate::FIELDS.contains(&inner) {
        return None;
    }
    Some((index, inner))
}
