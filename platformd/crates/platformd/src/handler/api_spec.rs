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
        let config = api.config();
        if let Err(error) = platform_domain::validate_fleet(
            &fleet,
            config.policy.fleet,
            config.policy.projects,
        ) {
            return Response::error(400, &error.to_string());
        }
        let reserved = platform_domain::reserve(&fleet.projects, config.policy.projects);
        let local_limits = match platform_domain::local_limits(
            config.policy.fleet,
            reserved,
            fleet.apps.len(),
        ) {
            Ok(limits) => limits,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        if let Err(error) = platform_domain::validate_with(fleet.apps.clone(), local_limits) {
            return Response::error(400, &error.to_string());
        }
        let spec = api.spec_file();
        let spec_guard = api
            .spec_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let old_projects: std::collections::BTreeSet<_> = spec
            .read()
            .ok()
            .and_then(|raw| platform_domain::parse_fleet(&raw).ok())
            .map_or_default(|existing| {
                existing
                    .projects
                    .into_iter()
                    .map(|project| project.name)
                    .collect()
            });
        if let Err(error) = spec.write(&body.yaml) {
            return Response::error(500, &error.to_string());
        }
        drop(spec_guard);
        for project in &fleet.projects {
            if !old_projects.contains(&project.name) {
                api.projects.request(project.name.as_str());
            }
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
