use axum::{
    body::Body,
    extract::{Path, Request as HttpRequest, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::Response as HttpResponse,
    routing::{get, post},
    serve::ListenerExt,
    Router,
};
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::task::{Context, Poll};

use crate::auth::Role;
use crate::context::Api;
use crate::handler::http::{
    api_bridge, api_bridge_inline, error, gate_not_found, gate_shell, inline_route, named_route,
    root_shell, route,
};

mod nginx;

const MAX_SSE_CONNECTIONS: usize = 16;
static SECURITY_HEADERS: LazyLock<[(HeaderName, HeaderValue); 7]> = LazyLock::new(|| {
    [
        (
            HeaderName::from_static("x-robots-tag"),
            HeaderValue::from_static("noindex, nofollow"),
        ),
        (
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ),
        (
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ),
        (
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ),
        (
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; \
                 script-src 'self' 'sha256-2oMHQW/orfHS6Lb88+e73QcTUawy1rhf4lJcL6ARpws=' 'sha256-pjC0oHm2jY20LL6xhFp6HyFFc0VddAAbBlQ1iSS8Vug='; \
                 style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data:; \
                 font-src 'self'; \
                 connect-src 'self'; \
                 object-src 'none'; \
                 base-uri 'self'; \
                 form-action 'self'; \
                 frame-ancestors 'none'",
            ),
        ),
        (
            HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
        ),
        (
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=63072000; includeSubDomains"),
        ),
    ]
});
const ROBOTS_TXT: &str = "User-agent: *\nDisallow: /\n";
const FAVICON_SVG: &str = include_str!("../console/public/favicon.svg");

pub async fn serve(api: Arc<Api>) -> std::io::Result<()> {
    let config = api.config();
    let listener = tokio::net::TcpListener::bind(&config.paths.api_bind).await?;
    if config.manage_systemd {
        crate::proxy::spawn(Arc::clone(&api));
    }
    nginx::spawn(Arc::clone(&api));
    spawn_telemetry(Arc::clone(&api));
    serve_on(listener, api).await
}

fn spawn_telemetry(api: Arc<Api>) {
    tokio::spawn(async move {
        let mut shutdown_rx = api.subscribe_shutdown();
        if *shutdown_rx.borrow() {
            return;
        }
        let mut host = tokio::time::interval(tokio::time::Duration::from_secs(1));
        let mut fleet = tokio::time::interval(tokio::time::Duration::from_secs(5));
        host.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        fleet.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                result = shutdown_rx.changed() => {
                    if result.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = host.tick() => api.refresh_host_metrics(),
                _ = fleet.tick() => api.refresh_unmanaged_units(),
            }
        }
    });
}

pub async fn serve_on(listener: tokio::net::TcpListener, api: Arc<Api>) -> std::io::Result<()> {
    let app = app(Arc::clone(&api));
    let mut shutdown_rx = api.subscribe_shutdown();
    let listener = listener.tap_io(|stream| {
        let _ = stream.set_nodelay(true);
    });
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
    let gate = GateLayer {
        api: Arc::clone(&api),
        live: Arc::new(AtomicUsize::new(0)),
        sse_live: Arc::new(AtomicUsize::new(0)),
    };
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
        .layer(gate)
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

fn apply_security_headers(response: &mut HttpResponse) {
    let headers = response.headers_mut();
    for (name, value) in SECURITY_HEADERS.iter() {
        headers.insert(name.clone(), value.clone());
    }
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
    api_bridge_inline(api, request, gate_not_found).await
}

fn auth_page_routes() -> Router<Arc<Api>> {
    use crate::handler::auth::{
        login_page, login_submit, logout, register_page, register_submit, setup_page, setup_submit,
    };
    Router::new()
        .route(
            "/auth/login",
            inline_route!(get, |api, request| login_page(api, request))
                .post(route!(post, login_submit)),
        )
        .route(
            "/auth/setup",
            route!(get, setup_page).post(route!(post, setup_submit)),
        )
        .route(
            "/auth/register",
            inline_route!(get, |api, request| register_page(api, request))
                .post(route!(post, register_submit)),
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
                api_bridge_inline(api, request, root_shell).await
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
                    api_bridge_inline(api, request, |api, request| {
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
                api_bridge_inline(api, request, |api, request| {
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
        .route(
            "/admin/users",
            inline_route!(get, |api, request| crate::handler::page(api, request)),
        )
        .route(
            "/admin/users/{name}/delete",
            inline_route!(get, |api, request| crate::handler::page(api, request))
                .post(named_route!(post, users::delete)),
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
        .route(
            "/admin/registries",
            inline_route!(get, |api, request| crate::handler::page(api, request)),
        )
        .route("/admin/registries/add", post(route!(post, registries::add)))
        .route(
            "/admin/registries/remove",
            post(route!(post, registries::remove)),
        )
        .route(
            "/admin/audit",
            inline_route!(get, |api, request| crate::handler::page(api, request)),
        )
        .route(
            "/admin/settings",
            inline_route!(get, |api, request| crate::handler::page(api, request)),
        )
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

#[derive(Clone)]
struct GateLayer {
    api: Arc<Api>,
    live: Arc<AtomicUsize>,
    sse_live: Arc<AtomicUsize>,
}

struct GateService<S> {
    inner: S,
    api: Arc<Api>,
    live: Arc<AtomicUsize>,
    sse_live: Arc<AtomicUsize>,
}

impl<S: Clone> Clone for GateService<S> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            api: Arc::clone(&self.api),
            live: Arc::clone(&self.live),
            sse_live: Arc::clone(&self.sse_live),
        }
    }
}

impl<S> tower::Layer<S> for GateLayer {
    type Service = GateService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        GateService {
            inner,
            api: Arc::clone(&self.api),
            live: Arc::clone(&self.live),
            sse_live: Arc::clone(&self.sse_live),
        }
    }
}

impl<S> tower::Service<HttpRequest> for GateService<S>
where
    S: tower::Service<HttpRequest, Response = HttpResponse, Error = std::convert::Infallible>
        + Clone
        + Send
        + 'static,
    S::Future: Send + 'static,
{
    type Response = HttpResponse;
    type Error = std::convert::Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<HttpResponse, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: HttpRequest) -> Self::Future {
        let path = request.uri().path();
        let is_sse = path == "/api/events" || path.ends_with("/logs/stream");
        let slot = if is_sse {
            admit_slot(&self.sse_live, MAX_SSE_CONNECTIONS)
        } else {
            admit_slot(&self.live, self.api.max_connections())
        };
        let Some(slot) = slot else {
            return Box::pin(async {
                Ok(error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "too many connections",
                ))
            });
        };
        let next = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, next);
        Box::pin(async move {
            let mut response = inner.call(request).await?;
            apply_security_headers(&mut response);
            if is_sse {
                let (parts, body) = response.into_parts();
                let stream = SlotStream {
                    inner: body.into_data_stream(),
                    _slot: slot,
                };
                Ok(HttpResponse::from_parts(parts, Body::from_stream(stream)))
            } else {
                drop(slot);
                Ok(response)
            }
        })
    }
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
