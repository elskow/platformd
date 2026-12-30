mod create;
mod list;
mod preview;
mod remove;
mod update;

use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::http::{api_bridge, route};
use crate::transport::Response;
use axum::{
    extract::{Path, Request as HttpRequest, State},
    routing::{get, post},
    Router,
};
use platform_domain::{ComponentOverrides, Name, ProjectSource, RepoSlug};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(serde::Deserialize)]
pub(super) struct ProjectBody {
    pub name: String,
    pub repo: String,
    pub branch: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub quota_mib: Option<u32>,
    #[serde(default)]
    pub quota_apps: Option<usize>,
    #[serde(default)]
    pub components: BTreeMap<String, ComponentOverrides>,
}

impl ProjectBody {
    pub(super) fn source(&self) -> Result<ProjectSource, Response> {
        let name = match Name::new(self.name.trim().to_string()) {
            Ok(name) => name,
            Err(error) => return Err(field_error("name", &error.to_string())),
        };
        let repo = match RepoSlug::new(self.repo.trim().to_string()) {
            Ok(repo) => repo,
            Err(error) => return Err(crate::handler::project_error(&error)),
        };
        let components = self
            .components
            .iter()
            .filter(|(_, overrides)| !overrides.is_empty())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let source = ProjectSource {
            name,
            repo,
            branch: self.branch.trim().to_string(),
            path: self.path.trim().to_string(),
            quota_mib: self.quota_mib,
            quota_apps: self.quota_apps,
            components,
        };
        if let Err(error) = source.validate() {
            return Err(crate::handler::project_error(&error));
        }
        Ok(source)
    }
}

pub(crate) fn router(router: Router<Arc<Api>>) -> Router<Arc<Api>> {
    let router = route!(router, get, "/api/projects", list::list);
    let router = route!(router, post, "/api/projects/preview", preview::preview);
    let router = route!(router, post, "/api/projects", create::create);
    let one = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            list::one(api, request, &name)
        })
        .await
    };
    let update_project =
        |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
            api_bridge(api, request, move |api, request| {
                update::update(api, request, &name)
            })
            .await
        };
    let sync = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            with_session(request, api, Role::Operator, |api, _| {
                let parsed = match Name::new(&name) {
                    Ok(parsed) => parsed,
                    Err(error) => return Response::error(400, &error.to_string()),
                };
                let fleet = match api.fleet() {
                    Ok(fleet) => fleet,
                    Err(message) => return Response::error(500, &message),
                };
                if !fleet.projects.iter().any(|project| project.name == parsed) {
                    return Response::error(404, &format!("no project named {parsed}"));
                }
                api.projects.request(parsed.as_str());
                Response::json(202, serde_json::json!({ "accepted": true }).to_string())
            })
        })
        .await
    };
    let delete_project =
        |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
            api_bridge(api, request, move |api, request| {
                remove::remove(api, request, &name)
            })
            .await
        };
    router
        .route(
            "/api/projects/{name}",
            get(one).put(update_project).delete(delete_project),
        )
        .route("/api/projects/{name}/sync", post(sync))
        .route(
            "/api/projects/{name}/builds/{build_id}/logs/stream",
            get(crate::handler::sse::project_build_logs_stream),
        )
}

fn field_error(field: &str, message: &str) -> Response {
    let fields = BTreeMap::from([(field.to_string(), message.to_string())]);
    Response::error_with_fields(400, message, &fields)
}
