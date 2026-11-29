use crate::context::Api;
use crate::handler::operator_csrf;
use crate::transport::{Request, Response};

pub fn resolve(api: &Api, request: &Request) -> Response {
    let _current = crate::session!(operator_csrf(api, request));
    let image = request.form("image").unwrap_or_default();
    let basic = crate::images::host_of(image.trim()).and_then(|host| stored_basic(api, &host));
    match crate::images::resolve_auth(image.trim(), basic.as_deref()) {
        Ok(pinned) => Response::json(200, serde_json::json!({ "pinned": pinned }).to_string()),
        Err(error) => Response::json(
            422,
            serde_json::json!({ "error": error.to_string() }).to_string(),
        ),
    }
}

fn stored_basic(api: &Api, host: &str) -> Option<String> {
    let file =
        platform_runtime::registry_auth::load(&api.home.join(&api.config.paths.registry_auth))
            .ok()?;
    file.basic(host).map(str::to_string)
}
