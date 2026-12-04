use super::api::{
    audit_api, console_apps, dashboard_api, detail_api, group_api, list_apps, reconcile_api,
    registries_api, retry_api, session_api, traces_api, user_action_api, users_api,
};
use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::{with_role, with_session};
use crate::server::{api_bridge, dto_bridge};
use crate::transport::{Request, Response};
use axum::{
    extract::{Path, Request as HttpRequest, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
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

macro_rules! api_route {
    ($router:expr, $method:ident, $path:expr, $handler:expr) => {
        $router.route(
            $path,
            $method(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    api_bridge(api, request, $handler).await
                },
            ),
        )
    };
}

macro_rules! api_name_route {
    ($router:expr, $method:ident, $path:expr, $handler:path) => {
        $router.route(
                    $path,
                    $method(
                        |State(api): State<Arc<Api>>,
                         Path(name): Path<String>,
                         request: HttpRequest| async move {
                            dto_bridge(api, request, move |api, request| {
                                $handler(request, api, &name)
                            })
                            .await
                        },
                    ),
                )
    };
}

pub(crate) fn routes() -> Router<Arc<Api>> {
    let router = Router::new();
    let router = api_route!(
        router,
        get,
        "/api/auth/mode",
        crate::handler::api_auth_pages::mode
    );
    let router = api_route!(
        router,
        post,
        "/api/auth/login",
        crate::handler::api_auth_pages::login
    );
    let router = api_route!(
        router,
        post,
        "/api/auth/setup",
        crate::handler::api_auth_pages::setup
    );
    let router = api_route!(
        router,
        post,
        "/api/auth/register",
        crate::handler::api_auth_pages::register
    );
    let router = api_route!(
        router,
        post,
        "/api/auth/logout",
        |request: &Request, api: &Api| crate::handler::auth::logout_api(api, request)
    );
    let router = api_route!(
        router,
        post,
        "/api/reconcile",
        |request: &Request, api: &Api| {
            with_session(request, api, Role::Operator, |api, _| reconcile_api(api))
        }
    );
    let router = api_route!(
        router,
        get,
        "/api/session",
        |request: &Request, api: &Api| {
            with_session(request, api, Role::Viewer, |_, current| {
                session_api(current)
            })
        }
    );
    let router = api_route!(
        router,
        get,
        "/api/palette",
        crate::handler::api_apps::palette
    );
    let router = api_route!(
        router,
        get,
        "/api/backups",
        crate::handler::api_apps::backups
    );
    let router = api_route!(
        router,
        get,
        "/api/snapshot",
        |request: &Request, api: &Api| with_role(request, api, Role::Viewer, list_apps)
    );
    let router = api_route!(
        router,
        get,
        "/api/dashboard",
        |request: &Request, api: &Api| with_role(request, api, Role::Viewer, dashboard_api)
    );
    let router = api_route!(router, get, "/api/users", |request: &Request, api: &Api| {
        with_role(request, api, Role::Owner, users_api)
    });
    let router = api_route!(
        router,
        post,
        "/api/users",
        |request: &Request, api: &Api| {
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
    let router = api_route!(
        router,
        get,
        "/api/registries",
        |request: &Request, api: &Api| with_role(request, api, Role::Owner, registries_api)
    );
    let router = api_route!(
        router,
        post,
        "/api/registries",
        |request: &Request, api: &Api| {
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
    let router = api_route!(
        router,
        post,
        "/api/registries/remove",
        |request: &Request, api: &Api| {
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
    let router = api_route!(router, get, "/api/audit", |request: &Request, api: &Api| {
        with_role(request, api, Role::Owner, audit_api)
    });
    let router = api_route!(router, get, "/api/trace", |request: &Request, api: &Api| {
        with_role(request, api, Role::Operator, traces_api)
    });
    let router = api_route!(
        router,
        get,
        "/api/deployments/new",
        crate::handler::api_apps::deploy_form
    );
    let router = api_route!(
        router,
        post,
        "/api/deployments",
        crate::handler::api_apps::create_deployment
    );
    let router = api_route!(router, get, "/api/apps", |request: &Request, api: &Api| {
        with_role(request, api, Role::Viewer, console_apps)
    });
    let router = api_route!(
        router,
        post,
        "/api/apps/group",
        |request: &Request, api: &Api| {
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
                dto_bridge(api, request, move |api, request| {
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
                if !matches!(action.as_str(), "start" | "stop") {
                    return (StatusCode::NOT_FOUND, "not found").into_response();
                }
                dto_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Operator, |api, _| {
                        crate::handler::api_apps::deployment_action_api(api, &name, &action)
                    })
                })
                .await
            },
        ),
    );
    let router = router.route(
        "/api/workloads/{name}/retry",
        post(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |request, api| {
                    with_role(request, api, Role::Operator, |api| retry_api(&name, api))
                })
                .await
            },
        ),
    );
    let router = router.route(
        "/api/apps/{name}/retry",
        post(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |request, api| {
                    with_role(request, api, Role::Operator, |api| retry_api(&name, api))
                })
                .await
            },
        ),
    );

    let router = router.route(
        "/api/apps/{name}/env",
        get(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::env_route(request, api, &name)
                })
                .await
            },
        )
        .put(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::env_route(request, api, &name)
                })
                .await
            },
        )
        .post(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::env_route(request, api, &name)
                })
                .await
            },
        ),
    );
    let router = api_name_route!(
        router,
        post,
        "/api/apps/{name}/backup",
        crate::handler::api_apps::backup_now
    );
    let router = api_name_route!(
        router,
        get,
        "/api/apps/{name}/form",
        crate::handler::api_apps::edit_form
    );

    let router = router.route(
        "/api/apps/{name}",
        get(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Viewer, |api, current| {
                        let can_operate = if current.account.can_operate() {
                            crate::handler::apps::CanOperate::Yes
                        } else {
                            crate::handler::apps::CanOperate::No
                        };
                        detail_api(&name, api, can_operate)
                    })
                })
                .await
            },
        )
        .put(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::save_form(request, api, &name)
                })
                .await
            },
        )
        .patch(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    crate::handler::api_apps::save_form(request, api, &name)
                })
                .await
            },
        )
        .delete(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                dto_bridge(api, request, move |api, request| {
                    with_session(request, api, Role::Operator, |api, current| {
                        crate::handler::api_apps::delete_app(api, current, &name, request)
                    })
                })
                .await
            },
        ),
    );

    router
}
