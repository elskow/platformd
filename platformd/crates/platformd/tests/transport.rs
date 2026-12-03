use platformd::context::Api;
use platformd::transport::{Request, Response};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

/// Whether the client half-closes its write side before the response is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HalfClose {
    Yes,
    No,
}

fn exchange(
    route: impl Fn(&Request, &Api) -> Response + Send + Sync + 'static,
    raw: &[u8],
) -> String {
    exchange_with(route, raw, HalfClose::No)
}

fn exchange_with(
    route: impl Fn(&Request, &Api) -> Response + Send + Sync + 'static,
    raw: &[u8],
    half_close: HalfClose,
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
    if half_close == HalfClose::Yes {
        let _ = stream.shutdown(std::net::Shutdown::Write);
    }
    let mut out = String::new();
    let _ = stream.read_to_string(&mut out);
    out
}

fn test_api() -> Api {
    use platformd::auth::{Accounts, AuthState, Sessions};
    use platformd::runtime::config::Config;
    let config =
        Config::parse("manage_systemd = false\n[paths]\nsnapshot = \"snapshot/status.json\"\n")
            .expect("default config");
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
fn an_oversized_body_is_refused_not_truncated() {
    let path = recorder("oversized");
    let sink = path.clone();
    let body = "x".repeat(platformd::transport::MAX_BODY_BYTES + 32);
    let raw = format!(
        "POST /apps/create HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let out = exchange(
        move |req, _api| {
            record(&sink, &req.body);
            Response::html("ok")
        },
        raw.as_bytes(),
    );
    assert!(
        out.starts_with("HTTP/1.1 413"),
        "an oversized body must be refused, got: {out}"
    );
    assert!(
        recorded(&path).is_empty(),
        "the handler must not run on a truncated body"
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
    let out = exchange_with(echo, b"", HalfClose::Yes);
    assert!(out.is_empty(), "nothing to answer, nothing written: {out}");
}

#[test]
fn a_header_flood_is_dropped() {
    let mut raw = b"GET / HTTP/1.1\r\nHost: localhost\r\n".to_vec();
    for i in 0..101 {
        raw.extend_from_slice(format!("X-Pad-{i}: abcdefgh\r\n").as_bytes());
    }
    raw.extend_from_slice(b"\r\n");
    let out = exchange(echo, &raw);
    assert!(
        out.is_empty(),
        "flooded connection must be dropped: {out:?}"
    );
}
