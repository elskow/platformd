use platformd::context::Api;
use platformd::transport::{Request, Response};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Each test records what the router saw in its own file. `exchange` answers on
/// a spawned thread and the harness runs tests in parallel, so a shared static
/// would race between tests.
fn recorder(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "platform-transport-{tag}-{}.body",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn record(path: &Path, body: &str) {
    std::fs::write(path, body).expect("record");
}

fn recorded(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Sends raw bytes at a real listener and returns the raw response bytes.
/// Exercising the socket loop is the point: header parsing, Content-Length
/// handling and the response encoder are invisible to `route()` tests.
fn exchange(
    route: impl Fn(&Request, &Api) -> Response + Send + Sync + 'static,
    raw: &[u8],
) -> String {
    exchange_with(route, raw, false)
}

fn exchange_with(
    route: impl Fn(&Request, &Api) -> Response + Send + Sync + 'static,
    raw: &[u8],
    half_close: bool,
) -> String {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let api = Arc::new(test_api());
    let route: platformd::transport::Router = Arc::new(route);
    std::thread::spawn(move || {
        let _ = platformd::transport::serve_once(listener, api, route);
    });

    let mut stream = std::net::TcpStream::connect(addr).expect("connect");
    stream.write_all(raw).expect("write");
    if half_close {
        let _ = stream.shutdown(std::net::Shutdown::Write);
    }
    let mut out = String::new();
    let _ = stream.read_to_string(&mut out);
    out
}

fn test_api() -> Api {
    use platformd::auth::{Accounts, AuthState, Sessions};
    use platformd::config::Config;
    let config = Config::parse("").expect("default config");
    Api::new(
        config,
        std::env::temp_dir(),
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        AuthState::new(Accounts::default(), Sessions::default()),
    )
}

fn echo(_req: &Request, _api: &Api) -> Response {
    Response::html("ok")
}

#[test]
fn a_well_formed_request_gets_a_response() {
    let out = exchange(echo, b"GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(out.starts_with("HTTP/1.1 200 OK"), "{out}");
    assert!(out.contains("Content-Length: 2"), "{out}");
    assert!(out.contains("Connection: close"), "{out}");
}

#[test]
fn a_post_body_reaches_the_router() {
    let path = recorder("post");
    let sink = path.clone();
    let out = exchange(
        move |req, _api| {
            record(&sink, &req.body);
            Response::html("ok")
        },
        b"POST /apps/create HTTP/1.1\r\nHost: localhost\r\nContent-Length: 11\r\n\r\nhello=world",
    );
    assert_eq!(recorded(&path), "hello=world");
    assert!(out.starts_with("HTTP/1.1 200 OK"), "{out}");
}

#[test]
fn an_oversized_body_is_capped_at_the_limit() {
    let path = recorder("oversized");
    let sink = path.clone();
    let body = "x".repeat(platformd::transport::MAX_BODY_BYTES + 32);
    let raw = format!(
        "POST /apps/create HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let _ = exchange(
        move |req, _api| {
            record(&sink, &req.body);
            Response::html("ok")
        },
        raw.as_bytes(),
    );
    assert_eq!(
        recorded(&path).len(),
        platformd::transport::MAX_BODY_BYTES,
        "the reader must stop at MAX_BODY_BYTES"
    );
}

#[test]
fn a_redirect_carries_the_location_header() {
    let out = exchange(
        |_req, _api| Response::redirect("/auth/login"),
        b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n",
    );
    assert!(out.starts_with("HTTP/1.1 303 See Other"), "{out}");
    assert!(out.contains("Location: /auth/login"), "{out}");
}

#[test]
fn a_cookie_survives_the_response_encoder() {
    let out = exchange(
        |_req, _api| Response::html("ok").with_cookie("a=b; Path=/".into()),
        b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n",
    );
    assert!(out.contains("Set-Cookie: a=b; Path=/"), "{out}");
}

#[test]
fn a_peer_that_disconnects_before_sending_is_dropped() {
    // The reader must notice EOF instead of blocking a thread on a dead socket.
    let out = exchange_with(echo, b"", true);
    assert!(out.is_empty(), "nothing to answer, nothing written: {out}");
}
