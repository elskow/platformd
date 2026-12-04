use crate::auth::Role;
use crate::context::Api;
use crate::handler::{actions, apps, deploy_wizard, deployments};
use crate::server::{dto_bridge, error, gate_shell};
use crate::transport::{Request, Response};
use axum::{
    extract::{Path, Request as HttpRequest, State},
    http::StatusCode,
    routing::{get, post},
    Router,
};
use std::sync::Arc;

macro_rules! route {
    ($method:ident, $handler:path) => {
        $method(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                dto_bridge(api, request, $handler).await
            },
        )
    };
}

macro_rules! named {
    ($method:ident, $handler:path) => {
        $method(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    $handler(api, request, &name)
                })
                .await
            },
        )
    };
}

pub(crate) fn routes() -> Router<Arc<Api>> {
    Router::new()
        .route("/apps/group", route!(post, apps::group))
        .route("/apps/validate", route!(post, apps::validate))
        .route("/deployments/create", route!(post, deploy_wizard::create))
        .route(
            "/deployments/validate",
            route!(post, deploy_wizard::validate),
        )
        .route("/apps/{name}", named!(get, apps::detail))
        .route(
            "/apps/{name}/{action}",
            get(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    match action.as_str() {
                        "logs" => {
                            dto_bridge(api, request, move |api, request| {
                                apps::logs(api, request, &name)
                            })
                            .await
                        }
                        "edit" | "delete" | "env" | "restore" => {
                            dto_bridge(api, request, |api, request| {
                                gate_shell(api, request, Role::Operator)
                            })
                            .await
                        }
                        _ => error(StatusCode::NOT_FOUND, "not found"),
                    }
                },
            )
            .post(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    let handler: fn(&Api, &Request, &str) -> Response = match action.as_str() {
                        "update" => apps::update,
                        "delete" => apps::delete,
                        "env" => apps::env_save,
                        "restore" => |api, request, name| {
                            actions::operate(api, request, |_| {
                                actions::restore_workload(api, request, name)
                            })
                        },
                        _ => return error(StatusCode::NOT_FOUND, "not found"),
                    };
                    dto_bridge(api, request, move |api, request| {
                        handler(api, request, &name)
                    })
                    .await
                },
            ),
        )
        .route(
            "/deployments/{name}/{action}",
            post(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    let handler: fn(&Api, &Request, &str) -> Response = match action.as_str() {
                        "start" => deployments::start,
                        "stop" => deployments::stop,
                        _ => return error(StatusCode::NOT_FOUND, "not found"),
                    };
                    dto_bridge(api, request, move |api, request| {
                        handler(api, request, &name)
                    })
                    .await
                },
            ),
        )
        .route(
            "/workloads/{name}/{action}",
            post(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    let handler: fn(&Api, &Request, &str) -> Response = match action.as_str() {
                        "retry" => |api, request, name| {
                            actions::operate(api, request, |_| {
                                actions::retry_workload(api, request, name)
                            })
                        },
                        "backup" => actions::backup_now,
                        "restore" => |api, request, name| {
                            actions::operate(api, request, |_| {
                                actions::restore_workload(api, request, name)
                            })
                        },
                        _ => return error(StatusCode::NOT_FOUND, "not found"),
                    };
                    dto_bridge(api, request, move |api, request| {
                        handler(api, request, &name)
                    })
                    .await
                },
            ),
        )
}
