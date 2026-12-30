use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::transport::{Request, Response};
use platform_domain::{render_fleet, validate_fleet, validate_with, Name};

#[derive(serde::Deserialize)]
struct Body {
    #[serde(default)]
    confirm: String,
}

pub(super) fn remove(api: &Api, request: &Request, raw_name: &str) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let body: Body = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        if body.confirm != raw_name {
            return Response::error(
                409,
                &format!("To remove {raw_name}, send {{\"confirm\":\"{raw_name}\"}}."),
            );
        }
        let name = match Name::new(raw_name) {
            Ok(name) => name,
            Err(error) => return Response::error(400, &error.to_string()),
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
        let Some(position) = document
            .projects
            .iter()
            .position(|project| project.name == name)
        else {
            return Response::error(404, &format!("no project named {name}"));
        };
        let removed_apps = api.projects.names(&name);
        document.projects.remove(position);
        document.routes.retain(|route| {
            if !removed_apps.is_empty() {
                return !removed_apps.contains(&route.name);
            }
            let matches_local = document.apps.iter().any(|app| app.name == route.name);
            let matches_other_project = document.projects.iter().any(|project| {
                route
                    .name
                    .as_str()
                    .strip_prefix(project.name.as_str())
                    .is_some_and(|rest| rest.starts_with('-'))
            });
            matches_local || matches_other_project
        });
        let config = api.config();
        if let Err(error) = validate_with(document.apps.clone(), config.policy.fleet) {
            return Response::error(409, &error.to_string());
        }
        if let Err(error) = validate_fleet(
            &document,
            config.policy.fleet,
            config.policy.projects,
        ) {
            return Response::error(409, &error.to_string());
        }
        if let Err(error) = spec.write(&render_fleet(
            &document.apps,
            &document.projects,
            &document.routes,
        )) {
            return Response::error(500, &error.to_string());
        }
        if !removed_apps.is_empty() {
            let _ = crate::runtime::Ports::remove(&api.ports_tbl_path(), &removed_apps);
        }
        if let Err(error) = api.projects.remove(&name) {
            return Response::error(500, &error);
        }
        drop(spec_guard);
        audit_record(
            api,
            &current.account.username,
            "removed project",
            name.as_str(),
            None,
        );
        crate::reconcile::spawn(api);
        Response::json(200, "{}".to_string())
    })
}
