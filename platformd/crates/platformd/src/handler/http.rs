use axum::{
    body::Body,
    extract::{ConnectInfo, Request as HttpRequest},
    http::{header, HeaderValue, StatusCode},
    response::Response as HttpResponse,
};
use http_body_util::{BodyExt, Limited};
use std::borrow::Cow;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use crate::auth::Role;
use crate::context::Api;
use crate::transport::protocol::parse_pairs;
use crate::transport::{query_value_cow, Request, RequestInfo, Response, MAX_BODY_BYTES};

pub(crate) struct RequestView<'a> {
    method: &'a str,
    path: &'a str,
    query: Option<&'a str>,
    headers: &'a axum::http::HeaderMap,
}

impl RequestInfo for RequestView<'_> {
    fn method_str(&self) -> &str {
        self.method
    }

    fn path_str(&self) -> &str {
        self.path
    }

    fn cookie_value(&self, name: &str) -> Option<&str> {
        for value in self.headers.get_all(header::COOKIE) {
            if let Ok(raw) = value.to_str() {
                if let Some(found) = crate::auth::parse_cookie_value(Some(raw), name) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn query_value_cow(&self, name: &str) -> Option<Cow<'_, str>> {
        self.query.and_then(|raw| query_value_cow(raw, name))
    }
}

pub(crate) async fn root_page(api: Arc<Api>, request: HttpRequest) -> HttpResponse {
    let (parts, body) = request.into_parts();
    if parts.method == axum::http::Method::GET {
        drop(body);
    } else if Limited::new(body, MAX_BODY_BYTES).collect().await.is_err() {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large");
    }
    let view = RequestView {
        method: parts.method.as_str(),
        path: parts.uri.path(),
        query: parts.uri.query(),
        headers: &parts.headers,
    };
    root_shell_http(&api, &view)
}

fn root_shell_http(api: &Api, request: &RequestView<'_>) -> HttpResponse {
    match crate::handler::auth::root_access(api, request) {
        Ok(true) => into_http(crate::handler::spa_shell()),
        Ok(false) => {
            let config = api.config();
            match config.branding.root_mode {
                crate::runtime::branding::RootMode::Landing => {
                    into_http(crate::handler::landing_shell())
                }
                crate::runtime::branding::RootMode::Login => {
                    into_http(Response::redirect("/auth/login"))
                }
                crate::runtime::branding::RootMode::Custom => {
                    if let Some(asset) = api.branding_custom_landing() {
                        crate::handler::branding::cached_asset_response(
                            asset,
                            Some(request.headers),
                        )
                    } else if let Some(url) = config.branding.custom_landing_url.as_deref() {
                        into_http(Response::redirect(url))
                    } else {
                        into_http(crate::handler::landing_shell())
                    }
                }
            }
        }
        Err(response) => into_http(response),
    }
}

pub(crate) fn gate_shell(api: &Api, request: &RequestView<'_>, role: Role) -> Response {
    match crate::handler::auth::require_page_access(api, request, role) {
        Ok(()) => crate::handler::spa_shell(),
        Err(response) => response,
    }
}

pub(crate) fn viewer_shell(api: &Api, request: &RequestView<'_>) -> Response {
    gate_shell(api, request, Role::Viewer)
}

pub(crate) fn gate_not_found(api: &Api, request: &RequestView<'_>) -> Response {
    match crate::handler::auth::require_page_access(api, request, Role::Viewer) {
        Ok(()) => crate::handler::spa_shell_with_status(404),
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
    let dto = match request_dto(request, limit).await {
        Ok(dto) => dto,
        Err(response) => return response,
    };
    match tokio::task::spawn_blocking(move || handler(&api, &dto)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "request handler panicked",
        ),
    }
}

pub(crate) async fn api_bridge_inline(
    api: Arc<Api>,
    request: HttpRequest,
    handler: impl FnOnce(&Api, &RequestView<'_>) -> Response,
) -> HttpResponse {
    let (parts, body) = request.into_parts();
    if parts.method == axum::http::Method::GET {
        drop(body);
    } else if Limited::new(body, MAX_BODY_BYTES).collect().await.is_err() {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "request body too large");
    }
    let view = RequestView {
        method: parts.method.as_str(),
        path: parts.uri.path(),
        query: parts.uri.query(),
        headers: &parts.headers,
    };
    into_http(handler(&api, &view))
}

async fn request_dto(request: HttpRequest, limit: usize) -> Result<Request, HttpResponse> {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let forwarded = request
        .headers()
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<IpAddr>().ok());
    let client_ip = match peer {
        Some(ip) if ip.is_loopback() => forwarded.or(Some(ip)),
        other => other,
    };
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, limit).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => {
            return Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "request body too large",
            ))
        }
    };
    Ok(to_dto(&parts, &body, client_ip))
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

macro_rules! inline_route {
    ($router:expr, $method:ident, $path:expr, $handler:expr) => {
        $router.route($path, inline_route!($method, $handler))
    };
    ($method:ident, $handler:expr) => {
        $method(
            |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                $crate::handler::http::api_bridge_inline(api, request, $handler).await
            },
        )
    };
}

pub(crate) use inline_route;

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
    let mut headers: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for (name, value) in header_map {
        let Ok(val) = value.to_str() else {
            continue;
        };
        let key = name.as_str();
        let sep = if key == "cookie" { "; " } else { ", " };
        if let Some(existing) = headers.get_mut(key) {
            existing.push_str(sep);
            existing.push_str(val);
        } else {
            headers.insert(key.to_string(), val.to_string());
        }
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
        body: if body.is_empty() {
            String::new()
        } else {
            String::from_utf8_lossy(body).into_owned()
        },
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
        .body(Body::from(response.body.into_bytes()))
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

pub(crate) fn error(status: StatusCode, message: &str) -> HttpResponse {
    into_http(crate::transport::Response::error(status.as_u16(), message))
}
