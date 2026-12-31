#![expect(
    clippy::await_holding_lock,
    reason = "terminal integration tests serialize process-wide environment configuration while awaiting harness startup"
)]

use platform_domain::{Kind, Lifecycle};
use platformd::auth::{Accounts, AuthState, LoginOutcome, Role, Sessions};
use platformd::context::Api;
use platformd::runtime::config::Config;
use platformd::runtime::terminal::ws::{self, WsFrame};
use platformd::runtime::workloads::{State, WorkloadState};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf};
use tokio::net::TcpStream;

fn unique_home(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "platformd-terminal-{tag}-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("home");
    path
}

struct Harness {
    addr: std::net::SocketAddr,
    api: Arc<Api>,
    owner_session: String,
    viewer_session: String,
    _home: PathBuf,
}

fn seed_workloads(api: &Api, now: u64) {
    let mut state = State::default();
    for (name, lifecycle, port) in [
        ("demo-web", Lifecycle::Running, 8101),
        ("asleep-web", Lifecycle::Asleep, 8102),
    ] {
        state.workloads.insert(
            name.into(),
            WorkloadState {
                lifecycle,
                port,
                kind: Kind::Web,
                deployment: None,
                always_on: false,
                missing_env_file: None,
                since: now,
                last_active: now,
            },
        );
    }
    api.store
        .update(api.state_path_ref(), |s| {
            *s = state.clone();
            Ok::<_, platformd::runtime::workloads::StateError>(())
        })
        .expect("write state");
}

fn serial_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct EnvGuard {
    key: &'static str,
    previous: Option<String>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = std::env::var(key).ok();
        std::env::set_var(key, value);
        EnvGuard { key, previous }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.previous {
            Some(value) => std::env::set_var(self.key, value),
            None => std::env::remove_var(self.key),
        }
    }
}

const DEFAULT_SCRIPT: &str = "#!/bin/sh\n\
if [ \"$1\" = \"exec\" ]; then\n\
  stty size 2>/dev/null || echo 'no-tty'\n\
  IFS= read -r line\n\
  printf 'GOT:%s\\n' \"$line\"\n\
  exit 0\n\
fi\n\
exit 0\n";

async fn start_harness(tag: &str) -> Harness {
    start_harness_with_script(tag, DEFAULT_SCRIPT).await
}

async fn start_harness_with_script(tag: &str, script: &str) -> Harness {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let home = unique_home(tag);
    let fake_podman = home.join("fake-podman.sh");
    std::fs::write(&fake_podman, script).expect("fake podman");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&fake_podman, std::fs::Permissions::from_mode(0o755))
            .expect("chmod fake podman");
    }

    std::fs::write(
        home.join("apps.yaml"),
        "apps:\n\
         \x20 - name: demo-web\n\
         \x20   image: ghcr.io/acme/demo@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         \x20 - name: asleep-web\n\
         \x20   image: ghcr.io/acme/sleep@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
    )
    .expect("apps.yaml");

    let cfg_path = home.join("config.toml");
    let raw_cfg = format!(
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[projects]\npodman_bin = \"{}\"\n",
        fake_podman.display()
    );
    std::fs::write(&cfg_path, &raw_cfg).expect("config.toml");
    let config = Config::parse(&raw_cfg).expect("config");

    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    let now = platformd::unix_now();
    auth.bootstrap_owner("owner", "correct-horse-battery", now)
        .expect("owner");
    auth.accounts
        .register("viewer", "viewer-viewer-viewer-pw", Role::Viewer, now)
        .expect("viewer");

    let owner_session = match auth
        .login("owner", "correct-horse-battery", now)
        .expect("login")
    {
        LoginOutcome::Session(id) => id,
        other => panic!("expected owner session, got {other:?}"),
    };
    let viewer_session = match auth
        .login("viewer", "viewer-viewer-viewer-pw", now)
        .expect("login")
    {
        LoginOutcome::Session(id) => id,
        other => panic!("expected viewer session, got {other:?}"),
    };

    let api = Arc::new(Api::new_with_config_path(
        config,
        cfg_path,
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ));

    seed_workloads(&api, now);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let api_bg = Arc::clone(&api);
    tokio::spawn(async move {
        let _ = platformd::server::serve_on(listener, api_bg).await;
    });

    Harness {
        addr,
        api,
        owner_session,
        viewer_session,
        _home: home,
    }
}

async fn send_upgrade(
    addr: std::net::SocketAddr,
    path: &str,
    cookie: Option<&str>,
    origin: Option<&str>,
) -> (BufReader<TcpStream>, u16, Vec<(String, String)>) {
    send_upgrade_with_recvbuf(addr, path, cookie, origin, None).await
}

async fn send_upgrade_with_recvbuf(
    addr: std::net::SocketAddr,
    path: &str,
    cookie: Option<&str>,
    origin: Option<&str>,
    recv_buffer: Option<u32>,
) -> (BufReader<TcpStream>, u16, Vec<(String, String)>) {
    let mut stream = if let Some(size) = recv_buffer {
        let socket = tokio::net::TcpSocket::new_v4().expect("socket");
        socket.set_recv_buffer_size(size).expect("recv buffer");
        socket.connect(addr).await.expect("connect")
    } else {
        TcpStream::connect(addr).await.expect("connect")
    };
    let mut req = format!(
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"
    );
    if let Some(cookie) = cookie {
        let _ = write!(
            req,
            "Cookie: {}={cookie}\r\n",
            platformd::handler::auth::SESSION_COOKIE
        );
    }
    if let Some(origin) = origin {
        let _ = write!(req, "Origin: {origin}\r\n");
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).await.expect("write req");
    stream.flush().await.expect("flush req");

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut status_line))
        .await
        .expect("status timeout")
        .expect("status");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse()
        .expect("u16");
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut line))
            .await
            .expect("header timeout")
            .expect("header");
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    (reader, status, headers)
}

async fn read_server_frame(
    reader: &mut BufReader<TcpStream>,
) -> Result<Option<WsFrame>, ws::WsError> {
    let mut frames = ws::WsReader::new_server(reader, 64 * 1024);
    frames.next_frame().await
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "websocket test helper mirrors the FIN flag as a bool"
)]
fn masked_frame(fin: bool, opcode: u8, payload: &[u8]) -> Vec<u8> {
    let key = [0x11u8, 0x22, 0x33, 0x44];
    let mut packet = Vec::with_capacity(payload.len() + 14);
    packet.push(if fin { 0x80 | opcode } else { opcode });
    if payload.len() <= 125 {
        packet.push(0x80 | u8::try_from(payload.len()).expect("len"));
    } else if u16::try_from(payload.len()).is_ok() {
        packet.push(0x80 | 0x7E);
        packet.extend_from_slice(&u16::try_from(payload.len()).expect("len").to_be_bytes());
    } else {
        packet.push(0x80 | 0x7F);
        packet.extend_from_slice(&u64::try_from(payload.len()).expect("len").to_be_bytes());
    }
    packet.extend_from_slice(&key);
    for (idx, b) in payload.iter().enumerate() {
        packet.push(*b ^ key[idx & 3]);
    }
    packet
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "websocket test helper mirrors the FIN flag as a bool"
)]
async fn write_masked_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    fin: bool,
    opcode: u8,
    payload: &[u8],
) {
    writer
        .write_all(&masked_frame(fin, opcode, payload))
        .await
        .expect("write ws frame");
    writer.flush().await.expect("flush ws frame");
}

async fn write_masked_text<W: AsyncWrite + Unpin>(writer: &mut W, text: &str) {
    write_masked_frame(writer, true, 0x1, text.as_bytes()).await;
}

async fn write_masked_binary<W: AsyncWrite + Unpin>(writer: &mut W, payload: &[u8]) {
    write_masked_frame(writer, true, 0x2, payload).await;
}

struct ChunkedReader {
    data: Vec<u8>,
    pos: usize,
    chunk: usize,
}

impl AsyncRead for ChunkedReader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let remaining = self.data.len() - self.pos;
        let len = remaining.min(buf.remaining()).min(self.chunk);
        if len > 0 {
            buf.put_slice(&self.data[self.pos..self.pos + len]);
            self.pos += len;
        }
        Poll::Ready(Ok(()))
    }
}

#[tokio::test]
async fn terminal_enforces_auth_origin_app_state_and_shell() {
    let _lock = serial_lock();
    let h = start_harness("guards").await;
    let origin = format!("http://{}", h.addr);

    let (_, st, _) = send_upgrade(h.addr, "/api/apps/demo-web/terminal", None, Some(&origin)).await;
    assert_eq!(st, 401, "unauthenticated must return 401");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal",
        Some(&h.viewer_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 403, "viewer must return 403");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal",
        Some(&h.owner_session),
        None,
    )
    .await;
    assert_eq!(st, 403, "missing Origin must return 403");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal",
        Some(&h.owner_session),
        Some("https://evil.example"),
    )
    .await;
    assert_eq!(st, 403, "cross-origin must return 403");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/missing-app/terminal",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 404, "unknown app must return 404");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/asleep-web/terminal",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 409, "asleep app must return 409");

    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=zsh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 400, "unsupported shell must return 400");
}

#[tokio::test]
async fn terminal_streams_pty_output_handles_resize_exit_and_audits() {
    let _lock = serial_lock();
    let h = start_harness("session").await;
    let origin = format!("http://{}", h.addr);

    let (mut reader, st, headers) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh&cols=80&rows=24",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 101, "expected 101 Switching Protocols");
    let accept = headers
        .iter()
        .find(|(k, _)| k == "sec-websocket-accept")
        .map(|(_, v)| v.as_str());
    assert_eq!(accept, Some("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));

    let ready = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader))
        .await
        .expect("ready timeout")
        .expect("ready frame")
        .expect("some ready");
    match ready {
        WsFrame::Text(text) => {
            assert!(text.contains("\"type\":\"ready\""), "{text}");
            assert!(text.contains("systemd-app-demo-web"), "{text}");
        }
        other => panic!("expected ready text frame, got {other:?}"),
    }

    write_masked_text(
        reader.get_mut(),
        r#"{"type":"resize","cols":100,"rows":30}"#,
    )
    .await;
    write_masked_text(reader.get_mut(), r#"{"type":"input","data":"hello-pty\n"}"#).await;

    let mut output = String::new();
    let mut saw_exit = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        let next =
            tokio::time::timeout(Duration::from_secs(2), read_server_frame(&mut reader)).await;
        let Ok(Ok(Some(frame))) = next else {
            break;
        };
        match frame {
            WsFrame::Binary(bytes) => output.push_str(&String::from_utf8_lossy(&bytes)),
            WsFrame::Text(text) if text.contains("\"type\":\"exit\"") => {
                assert!(text.contains("\"code\":0"), "{text}");
                saw_exit = true;
                break;
            }
            WsFrame::Close => break,
            _ => {}
        }
    }
    assert!(output.contains("GOT:hello-pty"), "output was: {output:?}");
    assert!(saw_exit, "expected exit frame after shell exited");

    let has_audit = h
        .api
        .auth
        .read()
        .expect("auth")
        .audit
        .recent(10)
        .iter()
        .any(|entry| {
            entry.action == "opened terminal" && entry.subject.as_deref() == Some("demo-web")
        });
    assert!(has_audit, "expected audit entry for opened terminal");

    // Confirm disconnect cleanup allows opening a second session immediately.
    let (_reader2, st2, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st2, 101);
}

#[tokio::test]
async fn ws_reader_reassembles_fragments_with_control_frames_across_split_reads() {
    let mut data = Vec::new();
    data.extend_from_slice(&masked_frame(false, 0x1, b"hel"));
    data.extend_from_slice(&masked_frame(true, 0x9, b"p"));
    data.extend_from_slice(&masked_frame(false, 0x0, b"lo "));
    data.extend_from_slice(&masked_frame(true, 0xA, b"q"));
    data.extend_from_slice(&masked_frame(true, 0x0, b"world"));
    let reader = ChunkedReader {
        data,
        pos: 0,
        chunk: 1,
    };
    let mut frames = ws::WsReader::new(reader, 1024);
    assert_eq!(
        frames.next_frame().await.expect("ping"),
        Some(WsFrame::Ping(b"p".to_vec()))
    );
    assert_eq!(
        frames.next_frame().await.expect("pong"),
        Some(WsFrame::Pong(b"q".to_vec()))
    );
    assert_eq!(
        frames.next_frame().await.expect("text"),
        Some(WsFrame::Text("hello world".into()))
    );
    assert_eq!(frames.next_frame().await.expect("eof"), None);

    let mut oversized = masked_frame(false, 0x2, &[1u8; 6]);
    oversized.extend_from_slice(&masked_frame(true, 0x0, &[2u8; 6]));
    let mut frames = ws::WsReader::new(std::io::Cursor::new(oversized), 10);
    assert!(matches!(
        frames.next_frame().await,
        Err(ws::WsError::TooLarge)
    ));

    let unmasked = vec![0x81, 0x02, b'h', b'i'];
    let mut frames = ws::WsReader::new(std::io::Cursor::new(unmasked), 1024);
    assert!(matches!(
        frames.next_frame().await,
        Err(ws::WsError::Protocol("client frame must be masked"))
    ));
}

#[tokio::test]
async fn terminal_handles_fragmented_input_with_interleaved_ping() {
    let _lock = serial_lock();
    let h = start_harness("fragmented").await;
    let origin = format!("http://{}", h.addr);
    let (mut reader, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 101);
    let ready = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader))
        .await
        .expect("ready timeout")
        .expect("ready frame")
        .expect("some ready");
    assert!(matches!(ready, WsFrame::Text(_)));

    write_masked_frame(reader.get_mut(), false, 0x1, br#"{"type":"in"#).await;
    write_masked_frame(reader.get_mut(), true, 0x9, b"hello").await;
    write_masked_frame(reader.get_mut(), true, 0x0, br#"put","data":"frag\n"}"#).await;

    let mut saw_pong = false;
    let mut output = String::new();
    let mut saw_exit = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(
            remaining.min(Duration::from_secs(2)),
            read_server_frame(&mut reader),
        )
        .await;
        match next {
            Ok(Ok(Some(WsFrame::Pong(payload)))) if payload == b"hello" => saw_pong = true,
            Ok(Ok(Some(WsFrame::Binary(bytes)))) => {
                output.push_str(&String::from_utf8_lossy(&bytes));
            }
            Ok(Ok(Some(WsFrame::Text(text)))) if text.contains("\"type\":\"exit\"") => {
                saw_exit = true;
                break;
            }
            Ok(Ok(Some(WsFrame::Close) | None) | Err(_)) | Err(_) => break,
            _ => {}
        }
    }
    assert!(saw_pong, "expected pong for interleaved ping");
    assert!(saw_exit, "expected shell exit after fragmented input");
    assert!(output.contains("GOT:frag"), "output was: {output:?}");
}

#[tokio::test]
async fn terminal_session_limit_returns_503_and_releases_on_disconnect() {
    let _lock = serial_lock();
    let h = start_harness("limit").await;
    let origin = format!("http://{}", h.addr);
    let mut readers = Vec::new();
    for _ in 0..8 {
        let (mut reader, st, _) = send_upgrade(
            h.addr,
            "/api/apps/demo-web/terminal?shell=sh",
            Some(&h.owner_session),
            Some(&origin),
        )
        .await;
        assert_eq!(st, 101);
        let ready = read_server_frame(&mut reader)
            .await
            .expect("ready frame")
            .expect("some ready");
        assert!(matches!(ready, WsFrame::Text(_)));
        readers.push(reader);
    }
    let (_, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 503, "ninth concurrent session must be rejected");

    drop(readers.pop());
    let mut replacement = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let (reader, st, _) = send_upgrade(
            h.addr,
            "/api/apps/demo-web/terminal?shell=sh",
            Some(&h.owner_session),
            Some(&origin),
        )
        .await;
        if st == 101 {
            replacement = Some(reader);
            break;
        }
    }
    assert!(
        replacement.is_some(),
        "slot was not released after disconnect"
    );
    drop(readers);
    drop(replacement);
    tokio::time::sleep(Duration::from_millis(200)).await;
}

#[tokio::test]
async fn terminal_idle_timeout_ignores_pty_output() {
    let _lock = serial_lock();
    let _idle = EnvGuard::set("PLATFORMD_TERMINAL_IDLE_SECS", "1");
    let _revalidate = EnvGuard::set("PLATFORMD_TERMINAL_REVALIDATE_SECS", "1");
    let script = "#!/bin/sh\n\
if [ \"$1\" = \"exec\" ]; then\n\
  while true; do printf 'tick\\n'; sleep 0.2; done\n\
fi\n\
exit 0\n";
    let h = start_harness_with_script("idle", script).await;
    let origin = format!("http://{}", h.addr);
    let (mut reader, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 101);
    let ready = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader))
        .await
        .expect("ready timeout")
        .expect("ready frame")
        .expect("some ready");
    assert!(matches!(ready, WsFrame::Text(_)));

    let mut saw_output = false;
    let mut saw_idle_error = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(
            remaining.min(Duration::from_secs(2)),
            read_server_frame(&mut reader),
        )
        .await;
        match next {
            Ok(Ok(Some(WsFrame::Binary(_)))) => saw_output = true,
            Ok(Ok(Some(WsFrame::Text(text))))
                if text.contains("\"type\":\"error\"") && text.contains("inactivity") =>
            {
                saw_idle_error = true;
                break;
            }
            Ok(Ok(Some(WsFrame::Close) | None) | Err(_)) | Err(_) => break,
            _ => {}
        }
    }
    assert!(saw_output, "expected PTY output before idle close");
    assert!(saw_idle_error, "expected inactivity error frame");
}

#[tokio::test]
async fn terminal_closes_on_session_revocation_and_shutdown() {
    let _lock = serial_lock();
    let _revalidate = EnvGuard::set("PLATFORMD_TERMINAL_REVALIDATE_SECS", "1");
    let h = start_harness("revoke").await;
    let origin = format!("http://{}", h.addr);
    let (mut reader, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 101);
    let ready = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader))
        .await
        .expect("ready timeout")
        .expect("ready frame")
        .expect("some ready");
    assert!(matches!(ready, WsFrame::Text(_)));

    assert!(h
        .api
        .auth
        .write()
        .expect("auth")
        .logout(&h.owner_session, platformd::unix_now()));
    let mut saw_revoked = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(remaining, read_server_frame(&mut reader)).await;
        match next {
            Ok(Ok(Some(WsFrame::Text(text)))) if text.contains("revoked") => {
                saw_revoked = true;
                break;
            }
            Ok(Ok(Some(WsFrame::Close) | None) | Err(_)) | Err(_) => break,
            _ => {}
        }
    }
    assert!(saw_revoked, "expected revocation error frame");

    let new_session = match h
        .api
        .auth
        .write()
        .expect("auth")
        .login("owner", "correct-horse-battery", platformd::unix_now())
        .expect("login")
    {
        LoginOutcome::Session(id) => id,
        other => panic!("expected session, got {other:?}"),
    };
    let (mut reader2, st2, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&new_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st2, 101);
    let ready = read_server_frame(&mut reader2)
        .await
        .expect("ready frame")
        .expect("some ready");
    assert!(matches!(ready, WsFrame::Text(_)));

    h.api.signal_shutdown();
    let mut closed = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(remaining, read_server_frame(&mut reader2)).await;
        match next {
            Ok(Ok(Some(WsFrame::Close) | None) | Err(_)) => {
                closed = true;
                break;
            }
            Ok(Ok(Some(_))) => {}
            Err(_) => break,
        }
    }
    assert!(closed, "expected shutdown to close terminal socket");
}

#[tokio::test]
async fn terminal_stalled_input_disconnects_with_error() {
    let _lock = serial_lock();
    let script = "#!/bin/sh\n\
if [ \"$1\" = \"exec\" ]; then\n\
  stty raw -echo 2>/dev/null\n\
  echo TERMINAL_READY\n\
  exec sleep 30\n\
fi\n\
exit 0\n";
    let h = start_harness_with_script("stalled-input", script).await;
    let origin = format!("http://{}", h.addr);
    let (mut reader, st, _) = send_upgrade(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
    )
    .await;
    assert_eq!(st, 101);
    let ready = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader))
        .await
        .expect("ready timeout")
        .expect("ready frame")
        .expect("some ready");
    assert!(matches!(ready, WsFrame::Text(_)));

    // Wait until the shell has switched the PTY to raw mode and is sleeping,
    // otherwise early input can race with stty's termios update.
    let sync_deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut synced = false;
    while tokio::time::Instant::now() < sync_deadline {
        let remaining = sync_deadline.saturating_duration_since(tokio::time::Instant::now());
        let Ok(Ok(Some(frame))) =
            tokio::time::timeout(remaining, read_server_frame(&mut reader)).await
        else {
            break;
        };
        if let WsFrame::Binary(bytes) = frame {
            if String::from_utf8_lossy(&bytes).contains("TERMINAL_READY") {
                synced = true;
                break;
            }
        }
    }
    assert!(synced, "shell did not signal it was ready for input");

    let chunk = vec![b'x'; 4096];
    let mut sent = 0;
    for _ in 0..128 {
        if tokio::time::timeout(
            Duration::from_secs(1),
            write_masked_binary(reader.get_mut(), &chunk),
        )
        .await
        .is_err()
        {
            break;
        }
        sent += 1;
    }
    assert!(sent > 0, "no terminal input frames were sent");
    let mut saw_error = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(remaining, read_server_frame(&mut reader)).await;
        match next {
            Ok(Ok(Some(WsFrame::Text(text)))) if text.contains("\"type\":\"error\"") => {
                saw_error = true;
                break;
            }
            Ok(Ok(Some(WsFrame::Close) | None) | Err(_)) | Err(_) => break,
            _ => {}
        }
    }
    assert!(saw_error, "expected stalled input error frame");
}

#[tokio::test]
async fn terminal_stalled_write_disconnects() {
    let _lock = serial_lock();
    let _write = EnvGuard::set("PLATFORMD_TERMINAL_WRITE_SECS", "1");
    let script = "#!/bin/sh\n\
if [ \"$1\" = \"exec\" ]; then\n\
  exec cat /dev/zero\n\
fi\n\
exit 0\n";
    let h = start_harness_with_script("stalled-output", script).await;
    let origin = format!("http://{}", h.addr);
    let (mut reader, st, _) = send_upgrade_with_recvbuf(
        h.addr,
        "/api/apps/demo-web/terminal?shell=sh",
        Some(&h.owner_session),
        Some(&origin),
        Some(4096),
    )
    .await;
    assert_eq!(st, 101);
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    let mut ended = false;
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if let Ok(Ok(Some(_))) =
            tokio::time::timeout(remaining, read_server_frame(&mut reader)).await
        {
            tokio::task::yield_now().await;
        } else {
            ended = true;
            break;
        }
    }
    assert!(ended, "bridge did not close stalled websocket");
}
