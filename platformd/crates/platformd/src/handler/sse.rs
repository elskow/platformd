use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response as HttpResponse,
    },
};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

use crate::auth::Role;
use crate::context::Api;
use crate::handler::http::collect_headers;
use crate::runtime::logs::LogLine;
use crate::transport::Request;

const DEFAULT_LOG_LINES: usize = 100;
const MAX_LOG_LINES: usize = 500;
const KEEP_ALIVE_SECS: u64 = 20;
const REVALIDATE_SECS: u64 = 15;

struct ChannelStream<T>(mpsc::Receiver<T>);

impl<T> futures_core::Stream for ChannelStream<T> {
    type Item = Result<T, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.poll_recv(cx).map(|item| item.map(Ok))
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct LogsQuery {
    lines: Option<usize>,
}

fn check_session_sync(
    api: &Api,
    headers: &BTreeMap<String, String>,
    needed: Role,
) -> Result<String, u16> {
    let dto = Request {
        method: "GET".to_string(),
        path: "/api/events".to_string(),
        query: BTreeMap::new(),
        headers: headers.clone(),
        body: String::new(),
        client_ip: None,
    };
    match crate::handler::auth::session(api, &dto) {
        Some(current) if current.account.role >= needed => Ok(current.id),
        Some(_) => Err(403),
        None => Err(401),
    }
}

fn session_still_valid(api: &Api, session_id: &str, needed: Role) -> bool {
    let now = crate::unix_now();
    api.auth.read().is_ok_and(|auth| {
        auth.account_for(session_id, now)
            .is_some_and(|account| !account.disabled && account.role >= needed)
    })
}

async fn check_session(
    api: Arc<Api>,
    headers: &HeaderMap,
    needed: Role,
) -> Result<String, HttpResponse> {
    let map = collect_headers(headers);
    let outcome = tokio::task::spawn_blocking(move || check_session_sync(&api, &map, needed)).await;
    match outcome {
        Ok(Ok(id)) => Ok(id),
        Ok(Err(403)) => Err((
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({ "error": "forbidden" })),
        )
            .into_response()),
        Ok(Err(_)) => Err((
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "authentication required" })),
        )
            .into_response()),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": "session check failed" })),
        )
            .into_response()),
    }
}

fn into_sse_response(rx: mpsc::Receiver<Event>) -> HttpResponse {
    let sse = Sse::new(ChannelStream(rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(KEEP_ALIVE_SECS)));
    let mut response = sse.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

pub(crate) async fn events(State(api): State<Arc<Api>>, headers: HeaderMap) -> HttpResponse {
    let session_id = match check_session(Arc::clone(&api), &headers, Role::Viewer).await {
        Ok(id) => id,
        Err(response) => return response,
    };
    let mut broadcast = api.subscribe_events();
    let mut shutdown = api.subscribe_shutdown();
    let (tx, rx) = mpsc::channel(16);
    tokio::spawn(async move {
        if *shutdown.borrow() {
            return;
        }
        let mut revalidate = tokio::time::interval(Duration::from_secs(REVALIDATE_SECS));
        revalidate.tick().await;
        loop {
            tokio::select! {
                () = tx.closed() => break,
                _ = shutdown.changed() => break,
                _ = revalidate.tick() => {
                    if !session_still_valid(&api, &session_id, Role::Viewer) {
                        break;
                    }
                }
                received = broadcast.recv() => match received {
                    Ok(()) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        if !session_still_valid(&api, &session_id, Role::Viewer) {
                            break;
                        }
                        if tx.send(Event::default().event("state").data("1")).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    });
    into_sse_response(rx)
}

pub(crate) async fn logs_stream(
    State(api): State<Arc<Api>>,
    Path(raw_name): Path<String>,
    Query(query): Query<LogsQuery>,
    headers: HeaderMap,
) -> HttpResponse {
    let session_id = match check_session(Arc::clone(&api), &headers, Role::Operator).await {
        Ok(id) => id,
        Err(response) => return response,
    };
    let Ok(name) = platform_domain::Name::new(&raw_name) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": "invalid app name" })),
        )
            .into_response();
    };
    let lines = query
        .lines
        .unwrap_or(DEFAULT_LOG_LINES)
        .clamp(1, MAX_LOG_LINES);
    let mut child = match crate::runtime::logs::spawn_follow(&name, lines) {
        Ok(child) => child,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": "journalctl stdout unavailable" })),
        )
            .into_response();
    };
    let mut shutdown = api.subscribe_shutdown();
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        let _child = child;
        if *shutdown.borrow() {
            return;
        }
        let mut reader = BufReader::new(stdout).lines();
        let mut revalidate = tokio::time::interval(Duration::from_secs(REVALIDATE_SECS));
        revalidate.tick().await;
        loop {
            tokio::select! {
                () = tx.closed() => break,
                _ = shutdown.changed() => break,
                _ = revalidate.tick() => {
                    if !session_still_valid(&api, &session_id, Role::Operator) {
                        break;
                    }
                }
                next = reader.next_line() => match next {
                    Ok(Some(line)) => {
                        if line.trim().is_empty() {
                            continue;
                        }
                        if !session_still_valid(&api, &session_id, Role::Operator) {
                            break;
                        }
                        let Some((timestamp, message)) = line.split_once(' ') else {
                            continue;
                        };
                        let payload = LogLine {
                            timestamp: timestamp.to_string(),
                            message: message.to_string(),
                        };
                        if let Ok(event) = Event::default().event("log").json_data(payload) {
                            if tx.send(event).await.is_err() {
                                break;
                            }
                        }
                    }
                    Ok(None) | Err(_) => break,
                }
            }
        }
    });
    into_sse_response(rx)
}

pub(crate) async fn project_build_logs_stream(
    State(api): State<Arc<Api>>,
    Path((raw_name, build_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> HttpResponse {
    let Ok(name) = platform_domain::Name::new(&raw_name) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": "invalid project name" })),
        )
            .into_response();
    };
    build_stream_response(
        api,
        headers,
        crate::runtime::projects::BuildKey::Project(name),
        build_id,
    )
    .await
}

fn done_event(record: &crate::runtime::projects::BuildRecord) -> Option<Event> {
    let state = match record.state {
        crate::runtime::projects::BuildState::Succeeded => "succeeded",
        crate::runtime::projects::BuildState::Failed => "failed",
        crate::runtime::projects::BuildState::Idle
        | crate::runtime::projects::BuildState::Building => return None,
    };
    Event::default()
        .event("done")
        .json_data(serde_json::json!({
            "state": state,
            "error": record.error,
        }))
        .ok()
}

pub(crate) async fn build_stream_response(
    api: Arc<Api>,
    headers: HeaderMap,
    key: crate::runtime::projects::BuildKey,
    build_id: String,
) -> HttpResponse {
    let session_id = match check_session(Arc::clone(&api), &headers, Role::Operator).await {
        Ok(id) => id,
        Err(response) => return response,
    };
    let sub = {
        let api = Arc::clone(&api);
        let id = build_id.clone();
        match tokio::task::spawn_blocking(move || api.projects.subscribe_build(&key, &id)).await {
            Ok(Some(sub)) => sub,
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(serde_json::json!({ "error": "build not found" })),
                )
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(serde_json::json!({ "error": "failed to open build log" })),
                )
                    .into_response();
            }
        }
    };
    let mut shutdown = api.subscribe_shutdown();
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        if *shutdown.borrow() {
            return;
        }
        let mut last_seq: Option<u64> = None;
        for (seq, line) in sub.lines {
            last_seq = Some(seq);
            let payload = serde_json::json!({ "seq": seq, "line": line });
            if let Ok(event) = Event::default().event("log").json_data(payload) {
                if tx.send(event).await.is_err() {
                    return;
                }
            }
        }
        if let Some(done) = done_event(&sub.record) {
            let _ = tx.send(done).await;
            return;
        }
        let Some(mut live) = sub.live else {
            return;
        };
        let mut revalidate = tokio::time::interval(Duration::from_secs(REVALIDATE_SECS));
        revalidate.tick().await;
        loop {
            tokio::select! {
                () = tx.closed() => break,
                _ = shutdown.changed() => break,
                _ = revalidate.tick() => {
                    if !session_still_valid(&api, &session_id, Role::Operator) {
                        break;
                    }
                }
                received = live.recv() => match received {
                    Ok(crate::runtime::projects::BuildEvent::Line { seq, line }) => {
                        if last_seq.is_some_and(|prev| seq <= prev) {
                            continue;
                        }
                        last_seq = Some(seq);
                        let payload = serde_json::json!({ "seq": seq, "line": line });
                        if let Ok(event) = Event::default().event("log").json_data(payload) {
                            if tx.send(event).await.is_err() {
                                break;
                            }
                        }
                    }
                    Ok(crate::runtime::projects::BuildEvent::Done(record)) => {
                        if let Some(done) = done_event(&record) {
                            let _ = tx.send(done).await;
                        }
                        break;
                    }
                    Err(
                        tokio::sync::broadcast::error::RecvError::Lagged(_)
                        | tokio::sync::broadcast::error::RecvError::Closed,
                    ) => break,
                }
            }
        }
    });
    into_sse_response(rx)
}
