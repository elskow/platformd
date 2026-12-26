use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::transport::{Request, Response};

#[derive(serde::Deserialize)]
struct SpecBody {
    yaml: String,
}

pub(super) fn get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, _| {
        let spec = api.spec_file();
        match spec.read() {
            Ok(yaml) => Response::json(
                200,
                serde_json::json!({
                    "path": spec.path().display().to_string(),
                    "yaml": yaml,
                })
                .to_string(),
            ),
            Err(error) => Response::error(500, &error.to_string()),
        }
    })
}

pub(super) fn save(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let body: SpecBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let fleet = match platform_domain::parse_fleet(&body.yaml) {
            Ok(fleet) => fleet,
            Err(error) => {
                return Response::error(400, &format!("apps.yaml does not parse: {error}"))
            }
        };
        if let Err(error) =
            platform_domain::validate_with(fleet.apps.clone(), api.config.policy.fleet)
        {
            return Response::error(400, &error.to_string());
        }
        if let Err(error) = platform_domain::validate_fleet(
            &fleet,
            api.config.policy.fleet,
            api.config.policy.projects,
        ) {
            return Response::error(400, &error.to_string());
        }
        let spec = api.spec_file();
        if let Err(error) = spec.write(&body.yaml) {
            return Response::error(500, &error.to_string());
        }
        audit_record(
            api,
            &current.account.username,
            "edited spec",
            "apps.yaml",
            Some(&spec.path().display().to_string()),
        );
        crate::reconcile::spawn(api);
        api.notify_state();
        Response::json(200, serde_json::json!({ "saved": true }).to_string())
    })
}
