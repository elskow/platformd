use super::handle::{RequestGuard, RouteRuntime};
use super::wake::{ensure_ready, Wake};
use crate::context::Api;
use bytes::Bytes;
use http_body_util::Full;
use hyper::body::{Body, Frame, Incoming, SizeHint};
use hyper::http::uri::{Parts as UriParts, PathAndQuery, Scheme};
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode, Uri};
use hyper_util::rt::TokioIo;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::error::Error;
use std::pin::Pin;
use std::sync::{Arc, LazyLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

type BoxError = Box<dyn Error + Send + Sync>;
enum ProxyBody {
    Incoming(GuardedBody),
    Full(Full<Bytes>),
}

impl Body for ProxyBody {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.get_mut() {
            ProxyBody::Incoming(body) => Pin::new(body).poll_frame(cx),
            ProxyBody::Full(body) => match Pin::new(body).poll_frame(cx) {
                Poll::Ready(Some(Ok(frame))) => Poll::Ready(Some(Ok(frame))),
                Poll::Ready(Some(Err(never))) => match never {},
                Poll::Ready(None) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            },
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            ProxyBody::Incoming(body) => Body::is_end_stream(body),
            ProxyBody::Full(body) => Body::is_end_stream(body),
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            ProxyBody::Incoming(body) => Body::size_hint(body),
            ProxyBody::Full(body) => Body::size_hint(body),
        }
    }
}

pub(super) async fn run(api: Arc<Api>) {
    let mut listeners: BTreeMap<u16, (Arc<RouteRuntime>, JoinHandle<()>)> = BTreeMap::new();
    let mut shutdown = api.subscribe_shutdown();
    loop {
        let routes = api.proxy.route_runtimes();
        let desired: BTreeMap<u16, Arc<RouteRuntime>> = routes
            .into_iter()
            .map(|route| (route.route.listen_port, route))
            .collect();
        listeners.retain(|port, (route, handle)| {
            let keep = desired
                .get(port)
                .is_some_and(|current| current.route == route.route)
                && !handle.is_finished();
            if !keep {
                handle.abort();
            }
            keep
        });
        for route in desired.values() {
            if listeners.contains_key(&route.route.listen_port) {
                continue;
            }
            let Ok(listener) = TcpListener::bind(("127.0.0.1", route.route.listen_port)).await
            else {
                continue;
            };
            let handle = spawn_listener(listener, Arc::clone(&api), Arc::clone(route));
            listeners.insert(route.route.listen_port, (Arc::clone(route), handle));
        }
        tokio::select! {
            () = api.proxy.changed() => {}
            changed = shutdown.changed() => {
                if changed.is_ok() && *shutdown.borrow() {
                    break;
                }
            }
            () = tokio::time::sleep(Duration::from_secs(30)) => {}
        }
    }
    for (_, (_, handle)) in listeners {
        handle.abort();
    }
}

fn spawn_listener(
    listener: TcpListener,
    api: Arc<Api>,
    route: Arc<RouteRuntime>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let _ = stream.set_nodelay(true);
            let api = Arc::clone(&api);
            let route = Arc::clone(&route);
            tokio::spawn(async move {
                let io = TokioIo::new(stream);
                let service = service_fn(move |request| {
                    handle_request(Arc::clone(&api), Arc::clone(&route), request)
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(io, service)
                    .with_upgrades()
                    .await;
            });
        }
    })
}

async fn handle_request(
    api: Arc<Api>,
    route: Arc<RouteRuntime>,
    request: Request<Incoming>,
) -> Result<Response<ProxyBody>, Infallible> {
    let guard = route.begin_request(crate::unix_now());
    if route.is_freezing() {
        route.wait_until_not_freezing().await;
    }
    let wake = ensure_ready(&api, &route).await;
    match wake {
        Wake::Unavailable => Ok(error_response(StatusCode::SERVICE_UNAVAILABLE, guard)),
        Wake::Starting => {
            if connect_until(route.route.target_port, Duration::from_secs(1))
                .await
                .is_none()
            {
                return Ok(error_response(StatusCode::BAD_GATEWAY, guard));
            }
            Ok(forward_ready(route, request, guard).await)
        }
        Wake::Ready => Ok(forward_ready(route, request, guard).await),
    }
}

async fn connect_until(port: u16, budget: Duration) -> Option<TcpStream> {
    let deadline = Instant::now() + budget;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let attempt = tokio::time::timeout(
            remaining.min(Duration::from_millis(250)),
            TcpStream::connect(("127.0.0.1", port)),
        )
        .await;
        if let Ok(Ok(stream)) = attempt {
            return Some(stream);
        }
        if Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn forward_ready(
    route: Arc<RouteRuntime>,
    request: Request<Incoming>,
    guard: RequestGuard,
) -> Response<ProxyBody> {
    let is_upgrade = request.headers().contains_key(hyper::header::UPGRADE);
    if !is_upgrade {
        return forward_plain(route, request, guard).await;
    }
    match tokio::time::timeout(
        Duration::from_millis(500),
        TcpStream::connect(("127.0.0.1", route.route.target_port)),
    )
    .await
    {
        Ok(Ok(stream)) => {
            let _ = stream.set_nodelay(true);
            forward_upgrade(request, guard, stream).await
        }
        _ => error_response(StatusCode::BAD_GATEWAY, guard),
    }
}

async fn forward_plain(
    route: Arc<RouteRuntime>,
    request: Request<Incoming>,
    guard: RequestGuard,
) -> Response<ProxyBody> {
    let (mut parts, body) = request.into_parts();
    clean_request_headers(&mut parts.headers, &PLAIN_HOP_HEADERS[..]);
    let uri = std::mem::take(&mut parts.uri);
    let Some(uri) = upstream_uri(uri, route.upstream_authority()) else {
        return error_response(StatusCode::BAD_GATEWAY, guard);
    };
    parts.uri = uri;
    let client = route.upstream_client();
    match client.request(Request::from_parts(parts, body)).await {
        Ok(response) => {
            let (parts, body) = response.into_parts();
            guarded_response(parts, body, guard)
        }
        Err(_) => error_response(StatusCode::BAD_GATEWAY, guard),
    }
}

async fn forward_upgrade(
    mut request: Request<Incoming>,
    guard: RequestGuard,
    stream: TcpStream,
) -> Response<ProxyBody> {
    let downstream_upgrade = hyper::upgrade::on(&mut request);
    let (mut parts, body) = request.into_parts();
    clean_request_headers(&mut parts.headers, &UPGRADE_HOP_HEADERS[..]);
    let uri = std::mem::take(&mut parts.uri);
    let Some(uri) = origin_uri(uri) else {
        return error_response(StatusCode::BAD_GATEWAY, guard);
    };
    parts.uri = uri;
    let io = TokioIo::new(stream);
    let Ok((mut sender, conn)) = hyper::client::conn::http1::handshake(io).await else {
        return error_response(StatusCode::BAD_GATEWAY, guard);
    };
    tokio::spawn(async move {
        let _ = conn.with_upgrades().await;
    });
    let Ok(mut upstream_response) = sender.send_request(Request::from_parts(parts, body)).await
    else {
        return error_response(StatusCode::BAD_GATEWAY, guard);
    };

    if upstream_response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let upstream_upgrade = hyper::upgrade::on(&mut upstream_response);
        let (parts, _body) = upstream_response.into_parts();
        tokio::spawn(async move {
            if let Ok(upstream) = upstream_upgrade.await {
                if let Ok(downstream) = downstream_upgrade.await {
                    let mut downstream = TokioIo::new(downstream);
                    let mut upstream = TokioIo::new(upstream);
                    let _ = tokio::io::copy_bidirectional(&mut downstream, &mut upstream).await;
                }
            }
            drop(guard);
        });
        return Response::from_parts(parts, empty_body());
    }

    let (parts, body) = upstream_response.into_parts();
    guarded_response(parts, body, guard)
}

fn upstream_uri(uri: Uri, authority: &hyper::http::uri::Authority) -> Option<Uri> {
    let mut parts = UriParts::from(uri);
    parts.scheme = Some(Scheme::HTTP);
    parts.authority = Some(authority.clone());
    if parts.path_and_query.is_none() {
        parts.path_and_query = Some(PathAndQuery::from_static("/"));
    }
    Uri::from_parts(parts).ok()
}

fn origin_uri(mut uri: Uri) -> Option<Uri> {
    if uri.scheme().is_none() && uri.authority().is_none() {
        return Some(uri);
    }
    let mut parts = UriParts::from(std::mem::take(&mut uri));
    parts.scheme = None;
    parts.authority = None;
    if parts.path_and_query.is_none() {
        parts.path_and_query = Some(PathAndQuery::from_static("/"));
    }
    Uri::from_parts(parts).ok()
}

fn guarded_response(
    mut parts: hyper::http::response::Parts,
    body: Incoming,
    guard: RequestGuard,
) -> Response<ProxyBody> {
    for name in RESPONSE_HOP_HEADERS.iter() {
        parts.headers.remove(name);
    }
    Response::from_parts(
        parts,
        ProxyBody::Incoming(GuardedBody {
            inner: body,
            _guard: guard,
        }),
    )
}

static UPGRADE_HOP_HEADERS: LazyLock<[hyper::header::HeaderName; 5]> = LazyLock::new(|| {
    [
        hyper::header::HeaderName::from_static("proxy-connection"),
        hyper::header::HeaderName::from_static("keep-alive"),
        hyper::header::HeaderName::from_static("transfer-encoding"),
        hyper::header::HeaderName::from_static("te"),
        hyper::header::HeaderName::from_static("trailer"),
    ]
});

static PLAIN_HOP_HEADERS: LazyLock<[hyper::header::HeaderName; 7]> = LazyLock::new(|| {
    [
        hyper::header::HeaderName::from_static("connection"),
        hyper::header::HeaderName::from_static("proxy-connection"),
        hyper::header::HeaderName::from_static("keep-alive"),
        hyper::header::HeaderName::from_static("transfer-encoding"),
        hyper::header::HeaderName::from_static("te"),
        hyper::header::HeaderName::from_static("trailer"),
        hyper::header::HeaderName::from_static("upgrade"),
    ]
});

static RESPONSE_HOP_HEADERS: LazyLock<[hyper::header::HeaderName; 9]> = LazyLock::new(|| {
    [
        hyper::header::HeaderName::from_static("connection"),
        hyper::header::HeaderName::from_static("proxy-connection"),
        hyper::header::HeaderName::from_static("keep-alive"),
        hyper::header::HeaderName::from_static("transfer-encoding"),
        hyper::header::HeaderName::from_static("te"),
        hyper::header::HeaderName::from_static("trailer"),
        hyper::header::HeaderName::from_static("upgrade"),
        hyper::header::HeaderName::from_static("proxy-authenticate"),
        hyper::header::HeaderName::from_static("proxy-authorization"),
    ]
});

fn clean_request_headers(
    headers: &mut hyper::HeaderMap,
    names: &[hyper::header::HeaderName],
) {
    for name in names {
        headers.remove(name);
    }
}

fn empty_body() -> ProxyBody {
    ProxyBody::Full(Full::new(Bytes::new()))
}

fn error_response(status: StatusCode, _guard: RequestGuard) -> Response<ProxyBody> {
    let mut response = Response::new(empty_body());
    *response.status_mut() = status;
    response
}

struct GuardedBody {
    inner: Incoming,
    _guard: RequestGuard,
}

impl Body for GuardedBody {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match Pin::new(&mut self.inner).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => Poll::Ready(Some(Ok(frame))),
            Poll::Ready(Some(Err(error))) => {
                let error: BoxError = Box::new(error);
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }

    fn is_end_stream(&self) -> bool {
        Body::is_end_stream(&self.inner)
    }

    fn size_hint(&self) -> SizeHint {
        Body::size_hint(&self.inner)
    }
}
