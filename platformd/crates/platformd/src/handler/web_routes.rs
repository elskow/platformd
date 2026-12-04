use crate::auth::Role;
use crate::context::Api;
use crate::handler::{actions, apps, deploy_wizard, deployments};
use crate::server::{dto_bridge, error, gate_shell};
use axum::{
    extract::{Path, Request as HttpRequest, State},
    http::StatusCode,
    routing::{get, post},
    Router,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<Api>> {
    Router::new()
        .route(
            "/apps/group",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, apps::group).await
                },
            ),
        )
        .route(
            "/apps/validate",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, apps::validate).await
                },
            ),
        )
        .route(
            "/deployments/create",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, deploy_wizard::create).await
                },
            ),
        )
        .route(
            "/deployments/validate",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, deploy_wizard::validate).await
                },
            ),
        )
        .route(
            "/apps/{name}",
            get(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    dto_bridge(api, request, move |api, request| {
                        apps::detail(api, request, &name)
                    })
                    .await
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
                    match action.as_str() {
                        "update" => {
                            dto_bridge(api, request, move |api, request| {
                                apps::update(api, request, &name)
                            })
                            .await
                        }
                        "delete" => {
                            dto_bridge(api, request, move |api, request| {
                                apps::delete(api, request, &name)
                            })
                            .await
                        }
                        "env" => {
                            dto_bridge(api, request, move |api, request| {
                                apps::env_save(api, request, &name)
                            })
                            .await
                        }
                        "restore" => {
                            dto_bridge(api, request, move |api, request| {
                                actions::operate(api, request, |_| {
                                    actions::restore_workload(api, request, &name)
                                })
                            })
                            .await
                        }
                        _ => error(StatusCode::NOT_FOUND, "not found"),
                    }
                },
            ),
        )
        .route(
            "/deployments/{name}/{action}",
            post(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    match action.as_str() {
                        "start" => {
                            dto_bridge(api, request, move |api, request| {
                                deployments::start(api, request, &name)
                            })
                            .await
                        }
                        "stop" => {
                            dto_bridge(api, request, move |api, request| {
                                deployments::stop(api, request, &name)
                            })
                            .await
                        }
                        _ => error(StatusCode::NOT_FOUND, "not found"),
                    }
                },
            ),
        )
        .route(
            "/workloads/{name}/{action}",
            post(
                |State(api): State<Arc<Api>>,
                 Path((name, action)): Path<(String, String)>,
                 request: HttpRequest| async move {
                    match action.as_str() {
                        "retry" => {
                            dto_bridge(api, request, move |api, request| {
                                actions::operate(api, request, |_| {
                                    actions::retry_workload(api, request, &name)
                                })
                            })
                            .await
                        }
                        "backup" => {
                            dto_bridge(api, request, move |api, request| {
                                actions::backup_now(api, request, &name)
                            })
                            .await
                        }
                        "restore" => {
                            dto_bridge(api, request, move |api, request| {
                                actions::operate(api, request, |_| {
                                    actions::restore_workload(api, request, &name)
                                })
                            })
                            .await
                        }
                        _ => error(StatusCode::NOT_FOUND, "not found"),
                    }
                },
            ),
        )
}
