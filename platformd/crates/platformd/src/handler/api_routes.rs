use super::api::{
    audit_api, console_apps, dashboard_api, detail_api, group_api, list_apps, reconcile_api,
    registries_api, retry_api, session_api, traces_api, user_action_api, users_api,
};
use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::{with_session, with_session_read};
use crate::handler::api_spec;
use crate::handler::http::{
    api_bridge, api_bridge_with_limit, inline_route, named_route, route, RequestView,
};
use crate::transport::{Request, Response};
use axum::{
    extract::{Path, Request as HttpRequest, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post, put},
    Router,
};
use std::sync::Arc;

#[derive(serde::Deserialize)]
struct CreateUserBody {
    username: String,
    password: String,
}

#[derive(serde::Deserialize)]
struct RegistryBody {
    host: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    verify: bool,
}

#[expect(
    clippy::too_many_lines,
    reason = "the API route table reads top to bottom"
)]
pub(crate) fn routes() -> Router<Arc<Api>> {
    let router = Router::new();
    let router = inline_route!(
        router,
        get,
        "/api/auth/mode",
        crate::handler::api_auth_pages::mode
    );
    let router = route!(
        router,
        post,
        "/api/auth/login",
        crate::handler::api_auth_pages::login
    );
    let router = route!(
        router,
        post,
        "/api/auth/setup",
        crate::handler::api_auth_pages::setup
    );
    let router = route!(
        router,
        post,
        "/api/auth/register",
        crate::handler::api_auth_pages::register
    );
    let router = route!(
        router,
        post,
        "/api/auth/logout",
        |api: &Api, request: &Request| crate::handler::auth::logout_api(api, request)
    );
    let router = inline_route!(
        router,
        get,
        "/api/spec",
        |api: &Api, request: &RequestView<'_>| { api_spec::get(api, request) }
    );
    let router = router.route(
        "/api/spec",
        put(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                api_bridge_with_limit(api, request, 128 * 1024, api_spec::save).await
            },
        ),
    );
    let router = route!(
        router,
        post,
        "/api/reconcile",
        |api: &Api, request: &Request| {
            with_session(request, api, Role::Operator, |api, _| reconcile_api(api))
        }
    );
    let router = inline_route!(
        router,
        get,
        "/api/session",
        |api: &Api, request: &RequestView<'_>| {
            crate::handler::auth::with_session_view(api, request, Role::Viewer, session_api)
        }
    );
    let router = inline_route!(
        router,
        get,
        "/api/palette",
        crate::handler::api_apps::palette
    );
    let router = inline_route!(
        router,
        get,
        "/api/backups",
        |api: &Api, request: &RequestView<'_>| crate::handler::api_apps::backups(api, request)
    );
    let router = inline_route!(
        router,
        get,
        "/api/snapshot",
        |api: &Api, request: &RequestView<'_>| {
            with_session_read(request, api, Role::Viewer, list_apps)
        }
    );
    let router = inline_route!(router, get, "/api/dashboard", |api: &Api,
                                                               request: &RequestView<
        '_,
    >| {
        with_session_read(request, api, Role::Viewer, dashboard_api)
    });
    let router = inline_route!(
        router,
        get,
        "/api/users",
        |api: &Api, request: &RequestView<'_>| {
            with_session_read(request, api, Role::Owner, users_api)
        }
    );
    let router = route!(
        router,
        post,
        "/api/users",
        |api: &Api, request: &Request| {
            with_session(request, api, Role::Owner, |api, current| {
                let body: CreateUserBody = match request.json() {
                    Ok(body) => body,
                    Err(response) => return response,
                };
                match crate::handler::users::create_user(
                    api,
                    current,
                    &body.username,
                    &body.password,
                ) {
                    Ok(username) => {
                        Response::json(201, serde_json::json!({ "username": username }).to_string())
                    }
                    Err(error) => Response::error(400, &error),
                }
            })
        }
    );
    let router = inline_route!(router, get, "/api/registries", |api: &Api,
                                                                request: &RequestView<
        '_,
    >| {
        with_session_read(request, api, Role::Owner, registries_api)
    });
    let router = route!(
        router,
        post,
        "/api/registries",
        |api: &Api, request: &Request| {
            with_session(request, api, Role::Owner, |api, current| {
                let body: RegistryBody = match request.json() {
                    Ok(body) => body,
                    Err(response) => return response,
                };
                match crate::handler::registries::add_credentials(
                    api,
                    current,
                    &body.host,
                    &body.username,
                    &body.password,
                    if body.verify {
                        crate::handler::registries::Verify::Yes
                    } else {
                        crate::handler::registries::Verify::No
                    },
                ) {
                    Ok(host) => {
                        Response::json(200, serde_json::json!({ "host": host }).to_string())
                    }
                    Err(error) => Response::error(400, &error),
                }
            })
        }
    );
    let router = route!(
        router,
        post,
        "/api/registries/remove",
        |api: &Api, request: &Request| {
            #[derive(serde::Deserialize)]
            struct Body {
                host: String,
            }
            with_session(request, api, Role::Owner, |api, current| {
                let body: Body = match request.json() {
                    Ok(body) => body,
                    Err(response) => return response,
                };
                match crate::handler::registries::remove_credentials(api, current, &body.host) {
                    Ok(host) => {
                        Response::json(200, serde_json::json!({ "host": host }).to_string())
                    }
                    Err(error) => Response::error(400, &error),
                }
            })
        }
    );
    let router = inline_route!(
        router,
        get,
        "/api/audit",
        |api: &Api, request: &RequestView<'_>| {
            with_session_read(request, api, Role::Owner, audit_api)
        }
    );
    let router = inline_route!(
        router,
        get,
        "/api/trace",
        |api: &Api, request: &RequestView<'_>| {
            with_session_read(request, api, Role::Operator, traces_api)
        }
    );
    let router = inline_route!(
        router,
        get,
        "/api/deployments/new",
        |api: &Api, request: &RequestView<'_>| {
            crate::handler::api_apps::deploy_form(api, request)
        }
    );
    let router = router.route(
        "/api/deployments/import-compose",
        post(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                api_bridge_with_limit(
                    api,
                    request,
                    128 * 1024,
                    crate::handler::deploy_wizard::compose::import,
                )
                .await
            },
        ),
    );
    let router = route!(
        router,
        post,
        "/api/deployments",
        crate::handler::api_apps::create_deployment
    );
    let router = inline_route!(
        router,
        get,
        "/api/apps",
        |api: &Api, request: &RequestView<'_>| {
            with_session_read(request, api, Role::Viewer, console_apps)
        }
    );
    let router = route!(
        router,
        post,
        "/api/apps/group",
        |api: &Api, request: &Request| {
            with_session(request, api, Role::Operator, |api, current| {
                group_api(api, request, &current.account.username)
            })
        }
    );

    let router = router.route(
        "/api/users/{name}/{action}",
        post(
            |State(api): State<Arc<Api>>,
             Path((name, action)): Path<(String, String)>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Owner, |api, current| {
                        user_action_api(api, current, &name, &action, request)
                    })
                })
                .await
            },
        ),
    );
    let router = router.route(
        "/api/deployments/{name}/{action}",
        post(
            |State(api): State<Arc<Api>>,
             Path((name, action)): Path<(String, String)>,
             request: HttpRequest| async move {
                if !matches!(action.as_str(), "start" | "stop" | "restart") {
                    return (StatusCode::NOT_FOUND, "not found").into_response();
                }
                api_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Operator, |api, current| {
                        crate::handler::api_apps::deployment_action_api(
                            api,
                            &current.account.username,
                            &name,
                            &action,
                        )
                    })
                })
                .await
            },
        ),
    );
    let router = router.route(
        "/api/deployments/{name}",
        delete(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::delete_deployment(api, request, &name)
                })
                .await
            },
        ),
    );
    let retry = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            with_session(request, api, Role::Operator, |api, _| retry_api(&name, api))
        })
        .await
    };
    let router = router
        .route("/api/workloads/{name}/retry", post(retry))
        .route("/api/apps/{name}/retry", post(retry));

    let restart = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            with_session(request, api, Role::Operator, |api, current| {
                match crate::handler::deployments::restart_workload(
                    api,
                    &current.account.username,
                    &name,
                ) {
                    Ok(()) => Response::json(
                        200,
                        serde_json::json!({ "restarted": true, "name": name }).to_string(),
                    ),
                    Err(e) => Response::error(400, &e),
                }
            })
        })
        .await
    };
    let router = router
        .route("/api/workloads/{name}/restart", post(restart))
        .route("/api/apps/{name}/restart", post(restart));

    let restore = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            crate::handler::api_apps::restore_app(api, request, &name)
        })
        .await
    };
    let router = router
        .route("/api/workloads/{name}/restore", post(restore))
        .route("/api/apps/{name}/restore", post(restore))
        .route(
            "/api/images/resolve",
            route!(post, crate::handler::api_apps::resolve_image),
        );

    let env = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            crate::handler::api_apps::env_route(api, request, &name)
        })
        .await
    };
    let router = router.route("/api/apps/{name}/env", get(env).put(env).post(env));
    let router = named_route!(
        router,
        post,
        "/api/apps/{name}/backup",
        crate::handler::api_apps::backup_now
    );
    let form = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            crate::handler::api_apps::edit_form(api, request, &name)
        })
        .await
    };
    let form_save =
        |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
            api_bridge(api, request, move |api, request| {
                crate::handler::api_apps::save_form(api, request, &name)
            })
            .await
        };
    let router = router.route("/api/apps/{name}/form", get(form).post(form_save));

    let save = |State(api): State<Arc<Api>>, Path(name): Path<String>, request: HttpRequest| async move {
        api_bridge(api, request, move |api, request| {
            crate::handler::api_apps::save_form(api, request, &name)
        })
        .await
    };
    let router = router.route(
        "/api/apps/{name}",
        get(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Viewer, |api, current| {
                        let can_operate = if current.account.can_operate() {
                            crate::handler::apps::CanOperate::Yes
                        } else {
                            crate::handler::apps::CanOperate::No
                        };
                        let lines = request
                            .query
                            .get("lines")
                            .and_then(|v| v.parse::<usize>().ok());
                        detail_api(&name, api, can_operate, lines)
                    })
                })
                .await
            },
        )
        .put(save)
        .patch(save)
        .delete(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Operator, |api, current| {
                        crate::handler::api_apps::delete_app(api, current, &name, request)
                    })
                })
                .await
            },
        ),
    );

    let router = router.route("/api/events", get(crate::handler::sse::events));
    let router = router.route(
        "/api/apps/{name}/logs/stream",
        get(crate::handler::sse::logs_stream),
    );
    let router = router.route(
        "/api/apps/{name}/terminal",
        get(crate::handler::terminal::connect),
    );
    let router = crate::handler::projects::router(router);
    let router = crate::handler::routes::router(router);
    let router = crate::handler::settings::router(router);
    let router = crate::handler::branding::router(router);
    crate::handler::github::router(router)
}
