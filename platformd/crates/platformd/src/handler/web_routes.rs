use crate::auth::Role;
use crate::context::Api;
use crate::handler::http::{api_bridge, api_bridge_inline, error, gate_shell, route, viewer_shell};
use crate::handler::{actions, apps, deploy_wizard, deployments};
use crate::transport::{Request, Response};
use axum::{
    extract::{Path, Request as HttpRequest, State},
    http::StatusCode,
    routing::{get, post},
    Router,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<Api>> {
    Router::new()
        .route("/apps/group", route!(post, apps::group))
        .route("/apps/validate", route!(post, apps::validate))
        .route("/deployments/create", route!(post, deploy_wizard::create))
        .route(
            "/deployments/validate",
            route!(post, deploy_wizard::validate),
        )
        .route(
            "/apps/{name}",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    api_bridge_inline(api, request, viewer_shell).await
                },
            ),
        )
        .route(
            "/apps/{name}/{action}",
            get(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    match action.as_str() {
                        "logs" => {
                            api_bridge(api, request, move |api, request| {
                                apps::logs(api, request, &name)
                            })
                            .await
                        }
                        "edit" | "delete" | "env" | "restore" => {
                            api_bridge_inline(api, request, |api, request| {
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
                        "restore" => actions::restore_workload,
                        _ => return error(StatusCode::NOT_FOUND, "not found"),
                    };
                    api_bridge(api, request, move |api, request| {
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
                    api_bridge(api, request, move |api, request| {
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
                        "retry" => actions::retry_workload,
                        "backup" => actions::backup_now,
                        "restore" => actions::restore_workload,
                        _ => return error(StatusCode::NOT_FOUND, "not found"),
                    };
                    api_bridge(api, request, move |api, request| {
                        handler(api, request, &name)
                    })
                    .await
                },
            ),
        )
}
