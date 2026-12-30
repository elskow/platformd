use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::transport::{Request, Response};
use platform_domain::{render_fleet, validate_fleet, ComponentOverrides, Name};
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
pub(super) struct UpdateProjectBody {
    #[serde(default)]
    pub quota_mib: Option<u32>,
    #[serde(default)]
    pub quota_apps: Option<usize>,
    #[serde(default)]
    pub components: Option<BTreeMap<String, ComponentOverrides>>,
}

pub(super) fn update(api: &Api, request: &Request, raw_name: &str) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let name = match Name::new(raw_name) {
            Ok(name) => name,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        let body: UpdateProjectBody = match request.json() {
            Ok(body) => body,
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
        let Some(project) = document
            .projects
            .iter_mut()
            .find(|project| project.name == name)
        else {
            return Response::error(404, &format!("no project named {name}"));
        };
        if let Some(quota_mib) = body.quota_mib {
            project.quota_mib = Some(quota_mib);
        }
        if let Some(quota_apps) = body.quota_apps {
            project.quota_apps = Some(quota_apps);
        }
        if let Some(components) = body.components {
            project.components = components
                .into_iter()
                .filter(|(_, overrides)| !overrides.is_empty())
                .collect();
        }
        let config = api.config();
        if let Err(error) = validate_fleet(&document, config.policy.fleet, config.policy.projects) {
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

        if let Err(message) = api.projects.reapply_overrides(&name) {
            return Response::error(400, &message);
        }
        audit_record(
            api,
            &current.account.username,
            "updated project limits",
            name.as_str(),
            None,
        );
        api.notify_state();
        crate::reconcile::spawn(api);
        Response::json(
            200,
            serde_json::json!({ "updated": name.as_str() }).to_string(),
        )
    })
}
