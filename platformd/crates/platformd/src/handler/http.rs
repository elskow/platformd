use axum::{
    body::Body,
    extract::{ConnectInfo, Request as HttpRequest},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response as HttpResponse},
};
use http_body_util::{BodyExt, Limited};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use crate::auth::Role;
use crate::context::Api;
use crate::transport::protocol::parse_pairs;
use crate::transport::{Request, Response, MAX_BODY_BYTES};

pub(crate) fn root_shell(api: &Api, request: &Request) -> Response {
    let unclaimed = api.auth.read().is_ok_and(|auth| auth.accounts.is_empty());
    if unclaimed {
        return Response::redirect("/auth/setup");
    }
    if crate::handler::auth::session(api, request).is_some() {
        crate::handler::spa_shell()
    } else {
        crate::handler::landing_shell()
    }
}

pub(crate) fn gate_shell(api: &Api, request: &Request, role: Role) -> Response {
    match crate::handler::auth::require_page(api, request, role) {
        Ok(_) => crate::handler::spa_shell(),
        Err(response) => response,
    }
}

pub(crate) fn viewer_shell(api: &Api, request: &Request) -> Response {
    gate_shell(api, request, Role::Viewer)
}

pub(crate) fn gate_not_found(api: &Api, request: &Request) -> Response {
    match crate::handler::auth::require_page(api, request, Role::Viewer) {
        Ok(_) => crate::handler::spa_shell_with_status(404),
        Err(response) => response,
    }
}

pub(crate) async fn api_bridge(
    api: Arc<Api>,
    request: HttpRequest,
    handler: impl FnOnce(&Api, &Request) -> Response + Send + 'static,
) -> HttpResponse {
    api_bridge_with_limit(api, request, MAX_BODY_BYTES, handler).await
}

pub(crate) async fn api_bridge_with_limit(
    api: Arc<Api>,
    request: HttpRequest,
    limit: usize,
    handler: impl FnOnce(&Api, &Request) -> Response + Send + 'static,
) -> HttpResponse {
    let client_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, limit).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large"),
    };
    let dto = to_dto(&parts, &body, client_ip);
    match tokio::task::spawn_blocking(move || handler(&api, &dto)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
    }
}

macro_rules! route {
    ($router:expr, $method:ident, $path:expr, $handler:expr) => {
        $router.route($path, route!($method, $handler))
    };
    ($method:ident, $handler:expr) => {
        $method(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                api_bridge(api, request, $handler).await
            },
        )
    };
}

pub(crate) use route;

macro_rules! named_route {
    ($router:expr, $method:ident, $path:expr, $handler:path) => {
        $router.route($path, named_route!($method, $handler))
    };
    ($method:ident, $handler:path) => {
        $method(
            |State(api): State<Arc<Api>>,
             Path(name): Path<String>,
             request: HttpRequest| async move {
                api_bridge(api, request, move |api, request| {
                    $handler(api, request, &name)
                })
                .await
            },
        )
    };
}

pub(crate) use named_route;

pub(crate) fn collect_headers(
    header_map: &axum::http::HeaderMap,
) -> std::collections::BTreeMap<String, String> {
    let mut headers = std::collections::BTreeMap::new();
    for (name, value) in header_map {
        let Ok(val) = value.to_str() else {
            continue;
        };
        let key = name.as_str().to_ascii_lowercase();
        let sep = if key == "cookie" { "; " } else { ", " };
        headers
            .entry(key)
            .and_modify(|existing: &mut String| {
                existing.push_str(sep);
                existing.push_str(val);
            })
            .or_insert_with(|| val.to_string());
    }
    headers
}

fn to_dto(parts: &axum::http::request::Parts, body: &[u8], client_ip: Option<IpAddr>) -> Request {
    let query = parts
        .uri
        .query()
        .map_or_else(std::collections::BTreeMap::new, parse_pairs);
    let headers = collect_headers(&parts.headers);
    Request {
        method: parts.method.as_str().to_string(),
        path: parts.uri.path().to_string(),
        query,
        headers,
        body: String::from_utf8_lossy(body).into_owned(),
        client_ip,
    }
}

pub(crate) fn into_http(response: Response) -> HttpResponse {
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
