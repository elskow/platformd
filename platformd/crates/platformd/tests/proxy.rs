use platform_domain::Name;
use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::context::Api;
use platformd::proxy::{self, Proxy, Route};
use platformd::runtime::workloads::{Lifecycle, StateError, WorkloadState};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn name(raw: &str) -> Name {
    Name::new(raw).expect("valid name")
}

fn route(name: &str, listen_port: u16, target_port: u16) -> Route {
    Route {
        name: Name::new(name).expect("valid route name"),
        listen_port,
        target_port,
    }
}

fn test_api(tag: &str) -> Arc<Api> {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let home = std::env::temp_dir().join(format!("platformd-proxy-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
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

fn put_workload(api: &Api, raw: &str, lifecycle: Lifecycle, deployment: Option<&str>) {
    let name = raw.to_string();
    api.store
        .update(&api.state_path(), move |state| {
            state.workloads.insert(
                name.clone(),
                WorkloadState {
                    lifecycle,
                    port: 8101,
                    kind: platform_domain::Kind::Web,
                    deployment: deployment.map(str::to_string),
                    always_on: false,
                    missing_env_file: None,
                    since: 1,
                    last_active: 1,
                },
            );
            if let Some(deployment) = deployment {
                state.stopped_deployments.insert(deployment.to_string());
            }
            Ok::<(), StateError>(())
        })
        .expect("state update");
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral");
    listener.local_addr().expect("local addr").port()
}

async fn wait_listening(port: u16) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("proxy did not listen on {port}");
}

async fn send(port: u16, request: &[u8]) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect proxy");
    stream.write_all(request).await.expect("write request");
    let mut out = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut out))
        .await
        .expect("response timeout")
        .expect("read response");
    String::from_utf8_lossy(&out).into_owned()
}

async fn upstream() -> (u16, tokio::sync::oneshot::Receiver<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let port = listener.local_addr().expect("local addr").port();
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
            let n = stream.read(&mut chunk).await.expect("read request");
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
        let _ = stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello")
            .await;
        let _ = stream.shutdown().await;
    });
    (port, rx)
}

#[test]
fn routes_are_sorted_deduped_and_notify() {
    let proxy = Proxy::new();
    let one = route("one", 8102, 9102);
    let two = route("two", 8101, 9101);
    proxy.set_routes(vec![one.clone(), two.clone(), one.clone()]);
    assert_eq!(proxy.routes(), vec![two, one]);
}

#[test]
fn request_activity_tracks_inflight_and_blocks_freezing() {
    let proxy = Proxy::new();
    let app = name("demo");
    let guard = proxy.begin_request(&app, 42);
    let rows = proxy.activity();
    assert_eq!(rows, vec![("demo".to_string(), 42, true)]);
    assert!(
        !proxy.try_begin_freezing(app.as_str()),
        "a request in flight prevents freezing"
    );
    drop(guard);
    let rows = proxy.activity();
    assert!(!rows[0].2, "the guard clears in-flight on drop");
    assert!(proxy.try_begin_freezing(app.as_str()));
    assert!(proxy.is_freezing(app.as_str()));
    proxy.end_freezing(app.as_str());
    assert!(!proxy.is_freezing(app.as_str()));
}

#[tokio::test]
async fn a_running_web_app_forwards_http_and_tracks_activity() {
    let api = test_api("forward");
    let (upstream_port, upstream_rx) = upstream().await;
    let listen_port = free_port().await;
    put_workload(&api, "demo", Lifecycle::Running, None);
    api.proxy
        .set_routes(vec![route("demo", listen_port, upstream_port)]);
    proxy::spawn(Arc::clone(&api));
    wait_listening(listen_port).await;

    let before = platformd::unix_now();
    let response = send(
        listen_port,
        b"GET /hello?x=1 HTTP/1.1\r\nHost: demo.test\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.ends_with("hello"), "{response}");
    let forwarded = upstream_rx.await.expect("upstream saw request");
    assert!(
        forwarded.starts_with("GET /hello?x=1 HTTP/1.1"),
        "{forwarded}"
    );

    for _ in 0..100 {
        let rows = api.proxy.activity();
        if !rows.is_empty() && rows[0].1 >= before && !rows[0].2 {
            api.signal_shutdown();
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("activity was not updated: {:?}", api.proxy.activity());
}

#[tokio::test]
async fn a_request_waits_while_the_app_is_being_frozen() {
    let api = test_api("freezing");
    let (upstream_port, upstream_rx) = upstream().await;
    let listen_port = free_port().await;
    put_workload(&api, "demo", Lifecycle::Running, None);
    api.proxy
        .set_routes(vec![route("demo", listen_port, upstream_port)]);
    proxy::spawn(Arc::clone(&api));
    wait_listening(listen_port).await;

    assert!(api.proxy.try_begin_freezing("demo"));
    let request = tokio::spawn(async move {
        send(
            listen_port,
            b"GET / HTTP/1.1\r\nHost: demo.test\r\nConnection: close\r\n\r\n",
        )
        .await
    });
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(
        !request.is_finished(),
        "request must wait while the app is freezing"
    );
    let mut rx = upstream_rx;
    assert!(rx.try_recv().is_err(), "upstream must not be contacted yet");
    api.proxy.clear_freezing();
    let response = request.await.expect("request task");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let _ = rx.await.expect("upstream request");
    api.signal_shutdown();
}

#[tokio::test]
async fn an_unavailable_target_returns_502_and_stopped_deployment_returns_503() {
    let api = test_api("errors");
    let listen_502 = free_port().await;
    let dead_port = free_port().await;
    put_workload(&api, "broken", Lifecycle::Running, None);
    api.proxy
        .set_routes(vec![route("broken", listen_502, dead_port)]);
    proxy::spawn(Arc::clone(&api));
    wait_listening(listen_502).await;
    let response = send(
        listen_502,
        b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 502"), "{response}");

    let listen_503 = free_port().await;
    put_workload(&api, "stopped", Lifecycle::Running, Some("shop"));
    api.proxy
        .set_routes(vec![route("stopped", listen_503, dead_port)]);
    wait_listening(listen_503).await;
    let response = send(
        listen_503,
        b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    api.signal_shutdown();
}

async fn read_head(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).await.expect("read request");
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

#[tokio::test]
async fn pooled_upstream_reuses_one_connection() {
    let api = test_api("keepalive");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let upstream_port = listener.local_addr().expect("local addr").port();
    let listen_port = free_port().await;
    put_workload(&api, "demo", Lifecycle::Running, None);
    api.proxy
        .set_routes(vec![route("demo", listen_port, upstream_port)]);
    proxy::spawn(Arc::clone(&api));
    wait_listening(listen_port).await;

    let (tx, rx) = tokio::sync::oneshot::channel();
    let upstream_task = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.expect("accept first");
        let first_request = read_head(&mut first).await;
        first
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .await
            .expect("first response");
        let (reused, first_request) = tokio::select! {
            _ = read_head(&mut first) => {
                first
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                    .await
                    .expect("second response");
                (true, first_request)
            }
            accepted = listener.accept() => {
                let (mut second, _) = accepted.expect("accept second");
                let _ = read_head(&mut second).await;
                second
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                    .await
                    .expect("second response");
                (false, first_request)
            }
        };
        let _ = tx.send((reused, first_request));
    });

    for _ in 0..2 {
        let response = send(
            listen_port,
            b"GET /hello HTTP/1.1\r\nHost: demo.test\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.ends_with("ok"), "{response}");
    }
    let (reused, first_request) = rx.await.expect("upstream result");
    let lower = first_request.to_ascii_lowercase();
    assert!(!lower.contains("connection: close"), "{first_request}");
    assert!(reused, "the upstream connection must be reused");
    upstream_task.await.expect("upstream task");
    api.signal_shutdown();
}
