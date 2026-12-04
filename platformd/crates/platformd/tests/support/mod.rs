#![allow(dead_code)]

use platformd::context::Api;
use platformd::transport::{Request, Response};

fn to_http(request: &Request) -> axum::extract::Request {
    let query = if request.query.is_empty() {
        String::new()
    } else {
        let pairs: Vec<String> = request
            .query
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!("?{}", pairs.join("&"))
    };
    let mut built = axum::http::Request::builder()
        .method(request.method.as_str())
        .uri(format!("{}{query}", request.path));
    for (name, value) in &request.headers {
        built = built.header(name.as_str(), value.as_str());
    }
    let mut built = built
        .body(axum::body::Body::from(request.body.clone()))
        .expect("test request");
    built
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            0,
        ))));
    built
}

fn from_http(response: axum::response::Response, body: bytes::Bytes) -> Response {
    let status = response.status().as_u16();
    let content_type = match response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
    {
        "text/html; charset=utf-8" => "text/html; charset=utf-8",
        "application/json" => "application/json",
        "application/javascript; charset=utf-8" => "application/javascript; charset=utf-8",
        "text/css; charset=utf-8" => "text/css; charset=utf-8",
        "text/plain; charset=utf-8" => "text/plain; charset=utf-8",
        "image/svg+xml" => "image/svg+xml",
        "font/woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            let name = match name.as_str() {
                "location" => "Location".to_string(),
                "set-cookie" => "Set-Cookie".to_string(),
                "cache-control" => "Cache-Control".to_string(),
                other => other.to_string(),
            };
            (name, value.to_str().unwrap_or_default().to_string())
        })
        .collect();
    Response {
        status,
        content_type,
        body: String::from_utf8_lossy(&body).into_owned(),
        headers,
    }
}

pub fn call(api: &std::sync::Arc<Api>, request: impl std::borrow::Borrow<Request>) -> Response {
    use tower::ServiceExt;
    static RT: std::sync::LazyLock<tokio::runtime::Runtime> = std::sync::LazyLock::new(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime")
    });
    RT.block_on(async {
        let app = platformd::server::app(std::sync::Arc::clone(api));
        let response = app
            .oneshot(to_http(request.borrow()))
            .await
            .expect("infallible router");
        let (parts, body) = response.into_parts();
        let bytes = http_body_util::BodyExt::collect(body)
            .await
            .expect("response body")
            .to_bytes();
        from_http(
            axum::response::Response::from_parts(parts, axum::body::Body::empty()),
            bytes,
        )
    })
}
