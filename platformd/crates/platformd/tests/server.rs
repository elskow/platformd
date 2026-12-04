//! The axum/hyper server: HTTP correctness from the framework, our routing and
//! handlers behind the blocking-pool bridge.

use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::context::Api;
use platformd::transport::MAX_BODY_BYTES;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn test_api(tag: &str) -> Arc<Api> {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let home = std::env::temp_dir().join(format!("platformd-server-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&home).expect("home");
    let config = platformd::runtime::config::Config::parse(
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[dns]\nsuffix = \"helmyl.com\"\n",
    )
    .expect("config");
    Arc::new(Api::new(
        config,
        home,
        Arc::new(AtomicBool::new(false)),
        AuthState::new(Accounts::default(), Sessions::default()),
    ))
}

async fn raw(addr: std::net::SocketAddr, request: &[u8]) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request).await.expect("write");
    let mut out = Vec::new();
    stream.read_to_end(&mut out).await.expect("read");
    String::from_utf8_lossy(&out).into_owned()
}

async fn start(
    tag: &str,
) -> (
    std::net::SocketAddr,
    Arc<Api>,
    tokio::task::JoinHandle<std::io::Result<()>>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let api = test_api(tag);
    let handle = tokio::spawn(platformd::server::serve_on(listener, Arc::clone(&api)));
    (addr, api, handle)
}

async fn stop(api: &Arc<Api>, handle: tokio::task::JoinHandle<std::io::Result<()>>) {
    api.shutdown.store(true, Ordering::SeqCst);
    let served = handle.await.expect("server task");
    assert!(served.is_ok(), "{served:?}");
}

#[tokio::test]
async fn the_server_serves_the_api_and_shuts_down_cleanly() {
    let (addr, api, handle) = start("api").await;
    let response = raw(
        addr,
        b"GET /api/auth/mode HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("\"mode\":\"setup\""), "{response}");
    stop(&api, handle).await;
}

#[tokio::test]
async fn an_oversized_body_is_rejected_before_the_handler() {
    let (addr, api, handle) = start("body").await;
    let payload = "a".repeat(MAX_BODY_BYTES + 1);
    let request = format!(
        "POST /api/auth/login HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let response = raw(addr, request.as_bytes()).await;
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
    stop(&api, handle).await;
}

#[tokio::test]
async fn the_legacy_table_keeps_404_and_405_behind_axum() {
    let (addr, api, handle) = start("fallback").await;
    let not_found = raw(
        addr,
        b"GET /admin/nope HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(not_found.starts_with("HTTP/1.1 404"), "{not_found}");
    let wrong_method = raw(
        addr,
        b"GET /admin/users/create HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(wrong_method.starts_with("HTTP/1.1 405"), "{wrong_method}");
    stop(&api, handle).await;
}

#[tokio::test]
async fn an_html_deep_link_reaches_the_console_shell_rules() {
    let (addr, api, handle) = start("deep-link").await;
    let console = raw(
        addr,
        b"GET /not-a-console-route HTTP/1.1\r\nHost: console.helmyl.com\r\nAccept: text/html\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(console.starts_with("HTTP/1.1 303"), "{console}");
    assert!(console.contains("location: /auth/"), "{console}");
    let api_miss = raw(
        addr,
        b"GET /api/not-a-route HTTP/1.1\r\nHost: console.helmyl.com\r\nAccept: text/html\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(api_miss.starts_with("HTTP/1.1 404"), "{api_miss}");
    stop(&api, handle).await;
}
