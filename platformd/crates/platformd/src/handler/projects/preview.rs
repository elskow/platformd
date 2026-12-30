use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::transport::{Request, Response};

pub(super) fn preview(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, _| {
        let body: super::ProjectBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let source = match body.source() {
            Ok(source) => source,
            Err(response) => return response,
        };
        match api.projects.evaluate(&source) {
            Ok(apps) => {
                let apps: Vec<_> = apps
                    .iter()
                    .map(|app| {
                        serde_json::json!({
                            "component": app.component,
                            "name": app.name.as_str(),
                            "kind": app.kind.label(),
                            "port": app.port,
                            "image": app.image,
                            "mem": app.mem.to_string(),
                            "cpu": app.cpu,
                        })
                    })
                    .collect();
                Response::json(
                    200,
                    serde_json::json!({ "apps": apps, "errors": [] }).to_string(),
                )
            }
            Err(errors) => Response::json(
                200,
                serde_json::json!({ "apps": [], "errors": errors }).to_string(),
            ),
        }
    })
}
