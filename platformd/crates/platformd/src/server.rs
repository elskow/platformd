use axum::{
    body::Body,
    extract::{ConnectInfo, Path, Request as HttpRequest, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response as HttpResponse},
    routing::{get, post},
    Router,
};
use http_body_util::{BodyExt, Limited};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::auth::Role;
use crate::context::{Api, Session};
use crate::handler::auth::session_from_cookie;
use crate::handler::{settle, Ctx, Guarded};
use crate::transport::protocol::{form_field, parse_pairs};
use crate::transport::{Request, Response, MAX_BODY_BYTES};

#[derive(Clone)]
struct AppState {
    api: Arc<Api>,
    live: Arc<AtomicUsize>,
}

pub async fn serve(api: Arc<Api>) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(&api.config.paths.api_bind).await?;
    serve_on(listener, api).await
}

pub async fn serve_on(listener: tokio::net::TcpListener, api: Arc<Api>) -> std::io::Result<()> {
    let app = app(Arc::clone(&api));
    let state = AppState {
        api: Arc::clone(&api),
        live: Arc::new(AtomicUsize::new(0)),
    };
    let app = app.layer(middleware::from_fn_with_state(state, admit));
    let shutdown = Arc::clone(&api.shutdown);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        while !shutdown.load(Ordering::Relaxed) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
}

pub fn app(api: Arc<Api>) -> Router {
    Router::new()
        .merge(admin_routes())
        .merge(auth_page_routes())
        .merge(shell_routes())
        .merge(crate::handler::web_routes::routes())
        .merge(crate::handler::api_routes::routes())
        .route(
            "/assets/{name}",
            get(|Path(name): Path<String>| async move {
                match crate::assets::get(&format!("/assets/{name}")) {
                    Some(asset) => HttpResponse::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, asset.content_type)
                        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                        .body(Body::from(asset.body))
                        .unwrap_or_else(|_| {
                            error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response")
                        }),
                    None => error(StatusCode::NOT_FOUND, "not found"),
                }
            }),
        )
        .with_state(api)
}

pub(crate) fn gate_shell(api: &Api, request: &Request, role: Role) -> Response {
    match crate::handler::auth::require_page(api, request, role) {
        Ok(_) => crate::handler::spa_shell(),
        Err(response) => response,
    }
}

pub(crate) async fn dto_bridge(
    api: Arc<Api>,
    request: HttpRequest,
    handler: impl FnOnce(&Api, &Request) -> Response + Send + 'static,
) -> HttpResponse {
    let client_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, MAX_BODY_BYTES).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large"),
    };
    let dto = to_dto(parts, &body, client_ip);
    match tokio::task::spawn_blocking(move || handler(&api, &dto)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
    }
}

pub(crate) async fn api_bridge(
    api: Arc<Api>,
    request: HttpRequest,
    handler: impl FnOnce(&Request, &Api) -> Response + Send + 'static,
) -> HttpResponse {
    let client_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, MAX_BODY_BYTES).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large"),
    };
    let dto = to_dto(parts, &body, client_ip);
    match tokio::task::spawn_blocking(move || handler(&dto, &api)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
    }
}

fn auth_page_routes() -> Router<Arc<Api>> {
    use crate::handler::auth::{
        login_page, login_submit, logout, register_page, register_submit, setup_page, setup_submit,
    };
    Router::new()
        .route(
            "/auth/login",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, login_page).await
                },
            )
            .post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, login_submit).await
                },
            ),
        )
        .route(
            "/auth/setup",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, setup_page).await
                },
            )
            .post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, setup_submit).await
                },
            ),
        )
        .route(
            "/auth/register",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, register_page).await
                },
            )
            .post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, register_submit).await
                },
            ),
        )
        .route(
            "/auth/logout",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, logout).await
                },
            ),
        )
        .route(
            "/images/resolve",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, crate::handler::images::resolve).await
                },
            ),
        )
}

fn shell_routes() -> Router<Arc<Api>> {
    let mut routes = Router::new();
    for path in [
        "/",
        "/dashboard",
        "/backups",
        "/apps",
        "/deployments/new",
        "/palette",
    ] {
        routes = routes.route(
            path,
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    dto_bridge(api, request, |api, request| {
                        gate_shell(api, request, Role::Viewer)
                    })
                    .await
                },
            ),
        );
    }
    routes
}

fn admin_routes() -> Router<Arc<Api>> {
    use crate::handler::{audit, registries, users};
    Router::new()
        .route(
            "/admin/users",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, users::page).await
                },
            )
        )
        .route(
            "/admin/users/{name}/delete",
            get(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    guarded(api, request, Some(name), users::delete_confirm).await
                },
            )
            .post(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    guarded(api, request, Some(name), users::delete).await
                },
            )
        )
        .route(
            "/admin/users/create",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, users::create).await
                },
            )
        )
        .route(
            "/admin/users/{name}/role",
            post(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    guarded(api, request, Some(name), users::set_role).await
                },
            )
        )
        .route(
            "/admin/users/{name}/toggle",
            post(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    guarded(api, request, Some(name), users::toggle).await
                },
            )
        )
        .route(
            "/admin/users/{name}/password",
            post(
                |State(api): State<Arc<Api>>,
                 Path(name): Path<String>,
                 request: HttpRequest| async move {
                    guarded(api, request, Some(name), users::reset_password).await
                },
            )
        )
        .route(
            "/admin/registries",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, registries::page).await
                },
            )
        )
        .route(
            "/admin/registries/add",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, registries::add).await
                },
            )
        )
        .route(
            "/admin/registries/remove",
            post(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, registries::remove).await
                },
            )
        )
        .route(
            "/admin/audit",
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    guarded(api, request, None, audit::page).await
                },
            )
        )
}

async fn guard_request(
    api: &Arc<Api>,
    mut request: HttpRequest,
    role: Role,
) -> Result<HttpRequest, HttpResponse> {
    let now = crate::unix_now();
    let cookie = request
        .headers()
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok());
    let Some(session) = session_from_cookie(api, cookie, now) else {
        return Err(Redirect::to("/auth/login").into_response());
    };
    if session.account.role < role {
        return Err(error(
            StatusCode::FORBIDDEN,
            "You do not have access to that. This page needs a higher role.",
        ));
    }
    if request.method() == axum::http::Method::GET {
        api.note_read();
    } else {
        let (parts, body) = request.into_parts();
        let body = match Limited::new(body, MAX_BODY_BYTES).collect().await {
            Ok(collected) => collected.to_bytes(),
            Err(_) => {
                return Err(error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "request body too large",
                ))
            }
        };
        let text = String::from_utf8_lossy(&body);
        let token = parts
            .headers
            .get("x-csrf-token")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
            .or_else(|| form_field(&text, "csrf"));
        let valid = token.as_deref().is_some_and(|token| {
            api.auth
                .read()
                .is_ok_and(|auth| auth.csrf_valid(token, &session.id, now))
        });
        if !valid {
            return Err(error(
                StatusCode::FORBIDDEN,
                "That form did not come from this console. The request was missing its security token.",
            ));
        }
        request = HttpRequest::from_parts(parts, Body::from(body));
    }
    request.extensions_mut().insert(session);
    Ok(request)
}

async fn guarded(
    api: Arc<Api>,
    request: HttpRequest,
    capture: Option<String>,
    handler: fn(&Ctx<'_>) -> Guarded,
) -> HttpResponse {
    match guard_request(&api, request, Role::Owner).await {
        Ok(request) => bridge(api, request, capture, handler).await,
        Err(response) => response,
    }
}

async fn bridge(
    api: Arc<Api>,
    request: HttpRequest,
    capture: Option<String>,
    handler: fn(&Ctx<'_>) -> Guarded,
) -> HttpResponse {
    let session = request.extensions().get::<Session>().cloned();
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, MAX_BODY_BYTES).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large"),
    };
    let dto = to_dto(parts, &body, None);
    match tokio::task::spawn_blocking(move || {
        let ctx = Ctx::new(&api, &dto, capture.as_deref(), session);
        settle(handler(&ctx))
    })
    .await
    {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
    }
}

fn admit_slot(live: &Arc<AtomicUsize>, cap: usize) -> Option<Slot> {
    live.try_update(Ordering::Relaxed, Ordering::Relaxed, |live| {
        (live < cap).then_some(live + 1)
    })
    .ok()
    .map(|_| Slot {
        live: Arc::clone(live),
    })
}

struct Slot {
    live: Arc<AtomicUsize>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn admit(State(state): State<AppState>, request: HttpRequest, next: Next) -> HttpResponse {
    let cap = state.api.config.policy.api.max_connections.get();
    let Some(slot) = admit_slot(&state.live, cap) else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "too many connections");
    };
    let response = next.run(request).await;
    drop(slot);
    response
}

fn to_dto(parts: axum::http::request::Parts, body: &[u8], client_ip: Option<IpAddr>) -> Request {
    let query = parts
        .uri
        .query()
        .map_or_else(std::collections::BTreeMap::new, parse_pairs);
    let headers = parts
        .headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_string(), value.to_string()))
        })
        .collect();
    Request {
        method: parts.method.as_str().to_string(),
        path: parts.uri.path().to_string(),
        query,
        headers,
        body: String::from_utf8_lossy(body).into_owned(),
        client_ip,
    }
}

fn into_http(response: Response) -> HttpResponse {
    let status = StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut built = HttpResponse::builder()
        .status(status)
        .header(header::CONTENT_TYPE, response.content_type);
    for (name, value) in response.headers {
        let (Ok(name), Ok(value)) = (
            axum::http::HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) else {
            continue;
        };
        built = built.header(name, value);
    }
    built
        .body(Body::from(response.body))
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

pub(crate) fn error(status: StatusCode, message: &str) -> HttpResponse {
    (status, axum::Json(serde_json::json!({ "error": message }))).into_response()
}
