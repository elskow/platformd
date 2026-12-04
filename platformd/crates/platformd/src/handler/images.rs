use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};

pub fn resolve(api: &Api, request: &Request) -> Response {
    let _current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let image = request.form("image").unwrap_or_default();
    let basic = crate::registry::resolve::host_of(image.trim()).and_then(|host| {
        let file = crate::runtime::registry_auth::load(&api.registry_auth_path()).ok()?;
        file.basic(&host).map(str::to_string)
    });
    match crate::registry::resolve::resolve_auth(image.trim(), basic.as_deref()) {
        Ok(pinned) => Response::json(200, serde_json::json!({ "pinned": pinned }).to_string()),
        Err(error) => Response::json(
            422,
            serde_json::json!({ "error": error.to_string() }).to_string(),
        ),
    }
}
