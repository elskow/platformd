use hyper_util::rt::TokioIo;
use platform_domain::Name;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{split, AsyncWrite};
use tokio::sync::mpsc;

use super::TerminalSlot;
use crate::context::Api;
use crate::runtime::terminal::{
    ws::{self, WsError, WsFrame},
    ShellKind, TerminalSession, WinSize,
};

const MAX_WS_FRAME_BYTES: usize = 64 * 1024;
const FRAME_CHANNEL_CAPACITY: usize = 16;
const KEEP_ALIVE_SECS: u64 = 20;
const REVALIDATE_SECS: u64 = 15;
const IDLE_TIMEOUT_SECS: u64 = 30 * 60;
const WRITE_TIMEOUT_SECS: u64 = 5;
const INPUT_TIMEOUT_SECS: u64 = 2;

fn trace(message: &str) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open("/dev/stderr") {
        let _ = writeln!(file, "TRACE bridge {message}");
    }
}

struct BridgeLimits {
    write_timeout: Duration,
    input_timeout: Duration,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ClientMessage {
    Input { data: String },
    Resize { cols: u16, rows: u16 },
}

fn env_secs(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0)
        .unwrap_or(default)
}

fn session_still_valid(api: &Api, session_id: &str) -> bool {
    let now = crate::unix_now();
    api.auth.read().is_ok_and(|auth| {
        auth.account_for(session_id, now)
            .is_some_and(|account| !account.disabled && account.role >= crate::auth::Role::Operator)
    })
}

async fn write_ws<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &WsFrame,
    limits: &BridgeLimits,
) -> bool {
    let result = matches!(
        tokio::time::timeout(limits.write_timeout, ws::write_frame(writer, frame)).await,
        Ok(Ok(()))
    );
    if !result {
        trace("write_ws failed or timed out");
    }
    result
}

async fn send_json<W: AsyncWrite + Unpin>(
    writer: &mut W,
    value: &serde_json::Value,
    limits: &BridgeLimits,
) -> bool {
    write_ws(writer, &WsFrame::Text(value.to_string()), limits).await
}

async fn send_exit<W: AsyncWrite + Unpin>(
    writer: &mut W,
    exit_rx: &mut Option<tokio::sync::oneshot::Receiver<Option<i32>>>,
    limits: &BridgeLimits,
) {
    let code = match exit_rx.take() {
        Some(rx) => tokio::time::timeout(Duration::from_secs(2), rx)
            .await
            .ok()
            .and_then(Result::ok)
            .flatten(),
        None => None,
    };
    let _ = send_json(
        writer,
        &serde_json::json!({ "type": "exit", "code": code }),
        limits,
    )
    .await;
    let _ = write_ws(writer, &WsFrame::Close, limits).await;
}

async fn forward_input<W: AsyncWrite + Unpin>(
    session: &TerminalSession,
    writer: &mut W,
    data: &[u8],
    limits: &BridgeLimits,
) -> bool {
    match tokio::time::timeout(limits.input_timeout, session.send_input(data)).await {
        Ok(Ok(())) => true,
        Ok(Err(message)) => {
            let _ = send_json(
                writer,
                &serde_json::json!({ "type": "error", "message": message }),
                limits,
            )
            .await;
            let _ = write_ws(writer, &WsFrame::Close, limits).await;
            false
        }
        Err(_) => {
            let _ = send_json(
                writer,
                &serde_json::json!({
                    "type": "error",
                    "message": "terminal input is stalled"
                }),
                limits,
            )
            .await;
            let _ = write_ws(writer, &WsFrame::Close, limits).await;
            false
        }
    }
}

async fn handle_client_frame<W: AsyncWrite + Unpin>(
    frame: Result<Option<WsFrame>, WsError>,
    session: &TerminalSession,
    writer: &mut W,
    last_client_activity: &mut Instant,
    limits: &BridgeLimits,
) -> bool {
    match frame {
        Ok(Some(WsFrame::Binary(bytes))) => {
            *last_client_activity = Instant::now();
            forward_input(session, writer, &bytes, limits).await
        }
        Ok(Some(WsFrame::Text(text))) => {
            if let Ok(msg) = serde_json::from_str::<ClientMessage>(&text) {
                match msg {
                    ClientMessage::Input { data } => {
                        *last_client_activity = Instant::now();
                        return forward_input(session, writer, data.as_bytes(), limits).await;
                    }
                    ClientMessage::Resize { cols, rows } => {
                        *last_client_activity = Instant::now();
                        let _ = session.resize(WinSize::clamped(cols, rows));
                    }
                }
            }
            true
        }
        Ok(Some(WsFrame::Ping(payload))) => write_ws(writer, &WsFrame::Pong(payload), limits).await,
        Ok(Some(WsFrame::Pong(_))) => true,
        Ok(Some(WsFrame::Close) | None) | Err(_) => false,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "the websocket bridge keeps reader task, frame loop, input forwarding, and shutdown ordering together"
)]
pub(super) async fn run(
    api: Arc<Api>,
    session_id: String,
    name: Name,
    shell: ShellKind,
    on_upgrade: hyper::upgrade::OnUpgrade,
    mut session: TerminalSession,
    _slot: TerminalSlot,
) {
    trace("waiting on_upgrade");
    let Ok(upgraded) = on_upgrade.await else {
        trace("on_upgrade failed");
        session.shutdown();
        return;
    };
    trace("upgraded");
    let limits = BridgeLimits {
        write_timeout: Duration::from_secs(env_secs(
            "PLATFORMD_TERMINAL_WRITE_SECS",
            WRITE_TIMEOUT_SECS,
        )),
        input_timeout: Duration::from_secs(INPUT_TIMEOUT_SECS),
    };
    let (ws_read, mut ws_write) = split(TokioIo::new(upgraded));

    trace("sending ready");
    if !send_json(
        &mut ws_write,
        &serde_json::json!({
            "type": "ready",
            "container": format!("systemd-app-{name}"),
            "shell": shell.label(),
        }),
        &limits,
    )
    .await
    {
        trace("ready failed");
        session.shutdown();
        return;
    }
    trace("ready sent");

    let (frame_tx, mut frame_rx) =
        mpsc::channel::<Result<Option<WsFrame>, WsError>>(FRAME_CHANNEL_CAPACITY);
    let reader_task = tokio::spawn(async move {
        let mut reader = ws::WsReader::new(ws_read, MAX_WS_FRAME_BYTES);
        loop {
            let next = reader.next_frame().await;
            let terminal = matches!(next, Ok(None) | Err(_));
            if frame_tx.send(next).await.is_err() || terminal {
                break;
            }
        }
    });

    let mut shutdown = api.subscribe_shutdown();
    let mut ping = tokio::time::interval(Duration::from_secs(KEEP_ALIVE_SECS));
    ping.tick().await;
    let revalidate_secs = env_secs("PLATFORMD_TERMINAL_REVALIDATE_SECS", REVALIDATE_SECS);
    let idle_timeout =
        Duration::from_secs(env_secs("PLATFORMD_TERMINAL_IDLE_SECS", IDLE_TIMEOUT_SECS));
    let mut revalidate = tokio::time::interval(Duration::from_secs(revalidate_secs));
    revalidate.tick().await;
    let mut last_client_activity = Instant::now();
    let mut exit_rx = session.take_exit_rx();
    let mut output_frames = 0u64;

    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    let _ = write_ws(&mut ws_write, &WsFrame::Close, &limits).await;
                    break;
                }
            }
            _ = ping.tick() => {
                if !write_ws(&mut ws_write, &WsFrame::Ping(Vec::new()), &limits).await {
                    break;
                }
            }
            _ = revalidate.tick() => {
                let err_msg = if !session_still_valid(&api, &session_id) {
                    Some("session expired or revoked")
                } else if last_client_activity.elapsed() >= idle_timeout {
                    Some("terminal closed after inactivity")
                } else {
                    None
                };
                if let Some(message) = err_msg {
                    let _ = send_json(
                        &mut ws_write,
                        &serde_json::json!({ "type": "error", "message": message }),
                        &limits,
                    )
                    .await;
                    let _ = write_ws(&mut ws_write, &WsFrame::Close, &limits).await;
                    break;
                }
            }
            chunk = session.output_rx().recv() => {
                if let Some(bytes) = chunk {
                    output_frames += 1;
                    if output_frames == 1 || output_frames.is_multiple_of(1024) {
                        trace(&format!("output frame {output_frames} len={}", bytes.len()));
                    }
                    if !write_ws(&mut ws_write, &WsFrame::Binary(bytes), &limits).await {
                        break;
                    }
                } else {
                    trace("output closed; sending exit");
                    send_exit(&mut ws_write, &mut exit_rx, &limits).await;
                    break;
                }
            }
            frame = frame_rx.recv() => {
        let Some(frame) = frame else {
            break;
        };
                if !handle_client_frame(
                    frame,
                    &session,
                    &mut ws_write,
                    &mut last_client_activity,
                    &limits,
                )
                .await
                {
                    break;
                }
            }
        }
    }

    trace("loop ended; aborting reader");
    reader_task.abort();
    let _ = reader_task.await;
    trace("calling session.shutdown");
    session.shutdown();
    trace("session.shutdown done");
}
