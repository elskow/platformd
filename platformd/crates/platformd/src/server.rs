//! The HTTP server: axum/hyper on tokio.
//!
//! The business layer is still synchronous (git, systemctl, file IO), so each
//! request is dispatched on the blocking pool. The route table runs inside that
//! task; features move to native axum routers route by route, and this adapter
//! disappears when the last one has moved.
//!
//! Admission control is here instead of in the old accept loop: an in-flight
//! request counter with the policy's connection cap answers a clean 503.

use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response as HttpResponse},
};
use http_body_util::{BodyExt, Limited};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::context::Api;
use crate::transport::protocol::parse_pairs;
use crate::transport::{Request, Response, MAX_BODY_BYTES};

#[derive(Clone)]
struct AppState {
    api: Arc<Api>,
    live: Arc<AtomicUsize>,
}

/// Bind the configured address and serve until `api.shutdown` is set.
pub async fn serve(api: Arc<Api>) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(&api.config.paths.api_bind).await?;
    serve_on(listener, api).await
}

/// Serve on an existing listener; the seam tests use.
pub async fn serve_on(listener: tokio::net::TcpListener, api: Arc<Api>) -> std::io::Result<()> {
    let state = Arc::new(AppState {
        api: Arc::clone(&api),
        live: Arc::new(AtomicUsize::new(0)),
    });
    let app = axum::Router::new()
        .fallback(dispatch)
        .layer(middleware::from_fn_with_state(Arc::clone(&state), admit))
        .with_state(state);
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

async fn admit(
    State(state): State<Arc<AppState>>,
    request: axum::extract::Request,
    next: Next,
) -> HttpResponse {
    let cap = state.api.config.policy.api.max_connections.get();
    let Some(slot) = admit_slot(&state.live, cap) else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "too many connections");
    };
    let response = next.run(request).await;
    drop(slot);
    response
}

/// Temporary bridge: run the existing synchronous route table on the blocking
/// pool. Removed once every feature has a native axum router.
async fn dispatch(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: axum::extract::Request,
) -> HttpResponse {
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, MAX_BODY_BYTES).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large"),
    };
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
    let request = Request {
        method: parts.method.as_str().to_string(),
        path: parts.uri.path().to_string(),
        query,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
        client_ip: Some(addr.ip()),
    };
    let api = Arc::clone(&state.api);
    match tokio::task::spawn_blocking(move || crate::handler::route(&request, &api)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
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

fn error(status: StatusCode, message: &str) -> HttpResponse {
    (status, axum::Json(serde_json::json!({ "error": message }))).into_response()
}
