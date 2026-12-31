use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::runtime::projects::{Fleet, Origin, ProjectState};
use crate::transport::{Request, Response};
use platform_domain::ProjectSource;

pub(super) fn list(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Viewer, |api, _| match body(api) {
        Ok(body) => Response::json(200, body.to_string()),
        Err(message) => Response::error(500, &message),
    })
}

pub(super) fn one(api: &Api, request: &Request, name: &str) -> Response {
    with_session(request, api, Role::Viewer, |api, _| {
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(message) => return Response::error(400, &message),
        };
        let Some(source) = fleet
            .projects
            .iter()
            .find(|project| project.name.as_str() == name)
        else {
            return Response::error(404, &format!("no project named {name}"));
        };
        Response::json(200, row(api, &fleet, source).to_string())
    })
}

fn body(api: &Api) -> Result<serde_json::Value, String> {
    let fleet = api.fleet()?;
    let rows: Vec<_> = fleet
        .projects
        .iter()
        .map(|source| row(api, &fleet, source))
        .collect();
    let config = api.config();
    let limits = config.policy.fleet;
    let reserved = platform_domain::reserve(&fleet.projects, config.policy.projects);
    Ok(serde_json::json!({
        "projects": rows,
        "limits": {
            "budget_mib": limits.budget_mib,
            "max_apps": limits.max_apps.get(),
            "enforce_limits": limits.enforce_limits,
        },
        "default_quota": {
            "mib": config.policy.projects.mib,
            "apps": config.policy.projects.apps,
        },
        "local_headroom": {
            "mib": limits.budget_mib.saturating_sub(reserved.mib),
            "apps": limits.max_apps.get().saturating_sub(reserved.apps),
        },
    }))
}

fn row(api: &Api, fleet: &Fleet, source: &ProjectSource) -> serde_json::Value {
    let snapshot = api.projects.view_snapshot(&source.name);
    let status = snapshot.status;
    let cached = snapshot.cached;
    let label = ProjectState::of(&status, cached.as_deref(), &fleet.stale, &source.name).label();
    let commit = status
        .commit
        .clone()
        .or_else(|| cached.as_ref().map(|cached| cached.commit.clone()));
    let evaluated_at = status
        .evaluated_at
        .or_else(|| cached.as_ref().map(|cached| cached.evaluated_at));
    let config = api.config();
    let quota = source.quota(config.policy.projects);
    let apps: Vec<_> = fleet
        .apps
        .iter()
        .filter(|app| belongs(fleet, &app.name, source))
        .map(|app| {
            serde_json::json!({
                "name": app.name.as_str(),
                "kind": app.kind.label(),
                "image": app.image.as_str(),
                "port": app.container_port(),
            })
        })
        .collect();
    let routed: Vec<_> = fleet
        .apps
        .iter()
        .filter(|app| belongs(fleet, &app.name, source))
        .filter_map(|app| {
            crate::handler::routes::effective_route_host(app, &fleet.routes, &config.dns.suffix)
                .map(|host| {
                    serde_json::json!({
                        "name": app.name.as_str(),
                        "host": host,
                    })
                })
        })
        .collect();
    let build = snapshot.build;
    let build = (build.state != crate::runtime::projects::BuildState::Idle).then_some(build);
    serde_json::json!({
        "name": source.name.as_str(),
        "repo": source.repo.as_str(),
        "branch": source.branch,
        "path": source.path,
        "quota": { "mib": quota.mib, "apps": quota.apps },
        "components": source.components,
        "status": {
            "state": label,
            "commit": commit,
            "evaluated_at": evaluated_at,
            "last_error": status.last_error,
        },
        "build": build,
        "apps": apps,
        "routed": routed,
    })
}

fn belongs(fleet: &Fleet, name: &platform_domain::Name, source: &ProjectSource) -> bool {
    matches!(
        fleet.origins.get(name),
        Some(Origin::Project(project)) if project == source.name.as_str()
    )
}
