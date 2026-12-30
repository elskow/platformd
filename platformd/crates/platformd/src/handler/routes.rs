use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::handler::http::{api_bridge, named_route, route};
use crate::transport::{Request, Response};
use axum::extract::{Path, Request as HttpRequest, State};
use axum::routing::{delete, get, put};
use axum::Router;
use platform_domain::{render_fleet, validate_fleet, Host, Name, RouteSource};
use std::sync::Arc;

#[derive(serde::Deserialize)]
struct RouteBody {
    #[serde(default)]
    host: Option<String>,
}

enum Change {
    Remove,
    Default,
    Host(Host),
}

pub(crate) fn router(router: Router<Arc<Api>>) -> Router<Arc<Api>> {
    let router = route!(router, get, "/api/routes", list);
    let router = named_route!(router, put, "/api/routes/{name}", set);
    named_route!(router, delete, "/api/routes/{name}", remove)
}

pub(crate) fn host_for(route: &RouteSource, suffix: &str) -> Option<String> {
    match &route.host {
        Some(host) => Some(host.to_string()),
        None => Host::with_suffix(&route.name, suffix)
            .ok()
            .map(|host| host.to_string()),
    }
}

fn list(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Viewer, |api, _| {
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(message) => return Response::error(400, &message),
        };
        let suffix = api.config().dns.suffix;
        let rows: Vec<_> = fleet
            .routes
            .iter()
            .filter_map(|route| {
                host_for(route, &suffix).map(|host| {
                    serde_json::json!({
                        "name": route.name.as_str(),
                        "host": host,
                        "url": format!("https://{host}"),
                        "configured": true,
                    })
                })
            })
            .collect();
        Response::json(200, serde_json::json!({ "routes": rows }).to_string())
    })
}

fn set(api: &Api, request: &Request, raw_name: &str) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let body: RouteBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let name = match Name::new(raw_name) {
            Ok(name) => name,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(message) => return Response::error(400, &message),
        };
        let Some(app) = fleet.apps.iter().find(|app| app.name == name) else {
            return Response::error(400, &format!("{name} is not a declared app"));
        };

        if !app.kind.serves_traffic() {
            return Response::error(
                400,
                &format!(
                    "{name} is a {} app and cannot have a public route",
                    app.kind.label()
                ),
            );
        }
        let change = match body.host {
            None => Change::Default,
            Some(raw) if raw.trim().is_empty() => Change::Remove,
            Some(raw) => match Host::new(raw) {
                Ok(host) => Change::Host(host),
                Err(error) => return Response::error(400, &error.to_string()),
            },
        };
        let (action, detail) = match apply_route_change(api, &name, change) {
            Ok(outcome) => outcome,
            Err(response) => return response,
        };
        audit_record(
            api,
            &current.account.username,
            action,
            name.as_str(),
            detail.as_deref(),
        );
        crate::reconcile::spawn(api);
        api.notify_state();
        Response::json(200, "{}".to_string())
    })
}

fn apply_route_change(
    api: &Api,
    name: &Name,
    change: Change,
) -> Result<(&'static str, Option<String>), Response> {
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec
        .read()
        .map_err(|error| Response::error(500, &error.to_string()))?;
    let mut document = platform_domain::parse_fleet(&raw)
        .map_err(|error| Response::error(400, &error.to_string()))?;
    let position = document.routes.iter().position(|route| route.name == *name);
    let action = match &change {
        Change::Remove => "removed route",
        Change::Default | Change::Host(_) => "set route",
    };
    let detail = match change {
        Change::Remove => {
            if let Some(index) = position {
                document.routes.remove(index);
            }
            None
        }
        Change::Default => {
            upsert(
                &mut document.routes,
                position,
                RouteSource {
                    name: name.clone(),
                    host: None,
                },
            );
            None
        }
        Change::Host(host) => {
            let detail = host.to_string();
            upsert(
                &mut document.routes,
                position,
                RouteSource {
                    name: name.clone(),
                    host: Some(host),
                },
            );
            Some(detail)
        }
    };
    let config = api.config();
    validate_fleet(&document, config.policy.fleet, config.policy.projects)
    .map_err(|error| crate::handler::project_error(&error))?;
    spec.write(&render_fleet(
        &document.apps,
        &document.projects,
        &document.routes,
    ))
    .map_err(|error| Response::error(500, &error.to_string()))?;
    Ok((action, detail))
}

fn remove(api: &Api, request: &Request, raw_name: &str) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let name = match Name::new(raw_name) {
            Ok(name) => name,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        let _spec_guard = api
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
        if let Some(index) = document.routes.iter().position(|route| route.name == name) {
            document.routes.remove(index);
        }
        let config = api.config();
        if let Err(error) = validate_fleet(
            &document,
            config.policy.fleet,
            config.policy.projects,
        ) {
            return crate::handler::project_error(&error);
        }
        if let Err(error) = spec.write(&render_fleet(
            &document.apps,
            &document.projects,
            &document.routes,
        )) {
            return Response::error(500, &error.to_string());
        }
        audit_record(
            api,
            &current.account.username,
            "removed route",
            name.as_str(),
            None,
        );
        crate::reconcile::spawn(api);
        api.notify_state();
        Response::json(200, "{}".to_string())
    })
}

fn upsert(routes: &mut Vec<RouteSource>, position: Option<usize>, route: RouteSource) {
    match position {
        Some(index) => routes[index] = route,
        None => routes.push(route),
    }
}
