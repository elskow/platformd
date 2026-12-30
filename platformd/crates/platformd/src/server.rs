use axum::{
    body::Body,
    extract::{Path, Request as HttpRequest, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response as HttpResponse,
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::auth::Role;
use crate::context::Api;
use crate::handler::http::{
    api_bridge, error, gate_not_found, gate_shell, named_route, root_shell, route,
};

#[derive(Clone)]
struct AppState {
    api: Arc<Api>,
    live: Arc<AtomicUsize>,
    sse_live: Arc<AtomicUsize>,
}

const MAX_SSE_CONNECTIONS: usize = 16;
const ROBOTS_TXT: &str = "User-agent: *\nDisallow: /\n";
const FAVICON_SVG: &str = include_str!("../console/public/favicon.svg");

pub async fn serve(api: Arc<Api>) -> std::io::Result<()> {
    let config = api.config();
    let listener = tokio::net::TcpListener::bind(&config.paths.api_bind).await?;
    if config.manage_systemd {
        crate::proxy::spawn(Arc::clone(&api));
    }
    serve_on(listener, api).await
}

pub async fn serve_on(listener: tokio::net::TcpListener, api: Arc<Api>) -> std::io::Result<()> {
    let app = app(Arc::clone(&api));
    let state = AppState {
        api: Arc::clone(&api),
        live: Arc::new(AtomicUsize::new(0)),
        sse_live: Arc::new(AtomicUsize::new(0)),
    };
    let app = app.layer(middleware::from_fn_with_state(state, admit));
    let mut shutdown_rx = api.subscribe_shutdown();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = shutdown_rx.wait_for(|&stopped| stopped).await;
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
        .route("/robots.txt", get(robots))
        .route("/favicon.svg", get(favicon_svg))
        .route("/favicon.ico", get(favicon_ico))
        .route(
            "/assets/{name}",
            get(|Path(name): Path<String>, headers: HeaderMap| async move {
                match crate::views::assets::get_name(&name) {
                    Some(asset) => {
                        let gzip = asset.gzip.filter(|_| accepts_gzip(&headers));
                        let mut builder = HttpResponse::builder()
                            .status(StatusCode::OK)
                            .header(header::CONTENT_TYPE, asset.content_type)
                            .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable");
                        if asset.gzip.is_some() {
                            builder = builder.header(header::VARY, "accept-encoding");
                        }
                        if gzip.is_some() {
                            builder = builder.header(header::CONTENT_ENCODING, "gzip");
                        }
                        builder
                            .body(Body::from(gzip.unwrap_or(asset.body)))
                            .unwrap_or_else(|_| {
                                error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response")
                            })
                    }
                    None => error(StatusCode::NOT_FOUND, "not found"),
                }
            }),
        )
        .fallback(console_route)
        .layer(middleware::from_fn(console_headers))
        .with_state(api)
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    let mut gzip = None;
    let mut wildcard = None;
    for value in headers.get_all(header::ACCEPT_ENCODING) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for entry in value.split(',') {
            let mut parts = entry.split(';');
            let coding = parts.next().unwrap_or_default().trim();
            let quality = parts
                .find_map(|part| {
                    let (name, value) = part.trim().split_once('=')?;
                    if name.trim().eq_ignore_ascii_case("q") {
                        value.trim().parse::<f32>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(1.0);
            if coding.eq_ignore_ascii_case("gzip") {
                gzip = Some(quality > 0.0);
            } else if coding == "*" {
                wildcard = Some(quality > 0.0);
            }
        }
    }
    gzip.or(wildcard).unwrap_or(false)
}

async fn console_headers(request: HttpRequest, next: Next) -> HttpResponse {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        ("x-robots-tag", "noindex, nofollow"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("x-frame-options", "DENY"),
        ("content-security-policy", "frame-ancestors 'none'"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
        ("strict-transport-security", "max-age=31536000"),
    ] {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response
}

async fn robots() -> HttpResponse {
    HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .body(Body::from(ROBOTS_TXT))
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

async fn favicon_svg() -> HttpResponse {
    HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .body(Body::from(FAVICON_SVG))
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

async fn favicon_ico() -> HttpResponse {
    HttpResponse::builder()
        .status(StatusCode::PERMANENT_REDIRECT)
        .header(header::LOCATION, "/favicon.svg")
        .body(Body::empty())
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

async fn console_route(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    let path = request.uri().path();
    let wants_html = request
        .headers()
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("text/html"));
    if request.method() != axum::http::Method::GET
        || !wants_html
        || path.starts_with("/api/")
        || path.starts_with("/assets/")
        || path.starts_with("/images/")
    {
        return error(StatusCode::NOT_FOUND, "not found");
    }
    api_bridge(api, request, gate_not_found).await
}

fn auth_page_routes() -> Router<Arc<Api>> {
    use crate::handler::auth::{
        login_page, login_submit, logout, register_page, register_submit, setup_page, setup_submit,
    };
    Router::new()
        .route(
            "/auth/login",
            route!(get, login_page).post(route!(post, login_submit)),
        )
        .route(
            "/auth/setup",
            route!(get, setup_page).post(route!(post, setup_submit)),
        )
        .route(
            "/auth/register",
            route!(get, register_page).post(route!(post, register_submit)),
        )
        .route("/auth/logout", route!(post, logout))
        .route(
            "/images/resolve",
            route!(post, crate::handler::images::resolve),
        )
}

fn shell_routes() -> Router<Arc<Api>> {
    let mut routes = Router::new().route(
        "/",
        get(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                api_bridge(api, request, root_shell).await
            },
        ),
    );
    for path in [
        "/dashboard",
        "/backups",
        "/apps",
        "/spec",
        "/projects",
        "/projects/new",
        "/deployments/new",
        "/palette",
        "/admin/github",
    ] {
        routes = routes.route(
            path,
            get(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    api_bridge(api, request, |api, request| {
                        gate_shell(api, request, Role::Viewer)
                    })
                    .await
                },
            ),
        );
    }
    routes.route(
        "/projects/{name}",
        get(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                api_bridge(api, request, |api, request| {
                    gate_shell(api, request, Role::Viewer)
                })
                .await
            },
        ),
    )
}

fn admin_routes() -> Router<Arc<Api>> {
    use crate::handler::{registries, users};
    Router::new()
        .route("/admin/users", get(route!(get, crate::handler::page)))
        .route(
            "/admin/users/{name}/delete",
            get(route!(get, crate::handler::page)).post(named_route!(post, users::delete)),
        )
        .route("/admin/users/create", post(route!(post, users::create)))
        .route(
            "/admin/users/{name}/role",
            post(named_route!(post, users::set_role)),
        )
        .route(
            "/admin/users/{name}/toggle",
            post(named_route!(post, users::toggle)),
        )
        .route(
            "/admin/users/{name}/password",
            post(named_route!(post, users::reset_password)),
        )
        .route("/admin/registries", get(route!(get, crate::handler::page)))
        .route("/admin/registries/add", post(route!(post, registries::add)))
        .route(
            "/admin/registries/remove",
            post(route!(post, registries::remove)),
        )
        .route("/admin/audit", get(route!(get, crate::handler::page)))
        .route("/admin/settings", get(route!(get, crate::handler::page)))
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
    let path = request.uri().path();
    let is_sse = path == "/api/events" || path.ends_with("/logs/stream");
    if is_sse {
        let Some(slot) = admit_slot(&state.sse_live, MAX_SSE_CONNECTIONS) else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "too many connections");
        };
        let response = next.run(request).await;
        let (parts, body) = response.into_parts();
        let stream = SlotStream {
            inner: body.into_data_stream(),
            _slot: slot,
        };
        return HttpResponse::from_parts(parts, Body::from_stream(stream));
    }
    let cap = state.api.config().policy.api.max_connections.get();
    let Some(slot) = admit_slot(&state.live, cap) else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "too many connections");
    };
    let response = next.run(request).await;
    drop(slot);
    response
}

struct SlotStream<S> {
    inner: S,
    _slot: Slot,
}

impl<S> futures_core::Stream for SlotStream<S>
where
    S: futures_core::Stream + Unpin,
{
    type Item = S::Item;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::pin::Pin::new(&mut self.inner).poll_next(cx)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
