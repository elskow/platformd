use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::transport::{Request, Response};
use platform_domain::{render_fleet, validate_fleet};

pub(super) fn create(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let body: super::ProjectBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let source = match body.source() {
            Ok(source) => source,
            Err(response) => return response,
        };
        let spec_guard = api
            .spec_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let spec = api.spec_file();
        let raw = match spec.read() {
            Ok(raw) => raw,
            Err(error) => return Response::error(500, &error.to_string()),
        };
        let mut document = match platform_domain::parse_fleet(&raw) {
            Ok(document) => document,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        let name = source.name.clone();
        document.projects.push(source);
        let config = api.config();
        if let Err(error) = validate_fleet(
            &document,
            config.policy.fleet,
            config.policy.projects,
        ) {
            return crate::handler::project_error(&error);
        }
        let reserved = platform_domain::reserve(&document.projects, config.policy.projects);
        let local_limits = match platform_domain::local_limits(
            config.policy.fleet,
            reserved,
            document.apps.len(),
        ) {
            Ok(limits) => limits,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        if let Err(error) = platform_domain::validate_with(document.apps.clone(), local_limits) {
            return Response::error(400, &error.to_string());
        }
        if let Err(error) = spec.write(&render_fleet(
            &document.apps,
            &document.projects,
            &document.routes,
        )) {
            return Response::error(500, &error.to_string());
        }
        drop(spec_guard);
        audit_record(
            api,
            &current.account.username,
            "added project",
            name.as_str(),
            None,
        );
        api.projects.request(name.as_str());
        crate::reconcile::spawn(api);
        Response::json(
            201,
            serde_json::json!({ "created": name.as_str() }).to_string(),
        )
    })
}
