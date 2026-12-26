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
use crate::runtime::logs::LogLine;
use crate::transport::Request;

const DEFAULT_LOG_LINES: usize = 100;
const MAX_LOG_LINES: usize = 500;
const KEEP_ALIVE_SECS: u64 = 20;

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

fn check_session(api: &Api, headers: &HeaderMap, needed: Role) -> Result<(), HttpResponse> {
    let map: BTreeMap<String, String> = headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|val| (name.as_str().to_string(), val.to_string()))
        })
        .collect();
    let dto = Request {
        method: "GET".to_string(),
        path: "/api/events".to_string(),
        query: BTreeMap::new(),
        headers: map,
        body: String::new(),
        client_ip: None,
    };
    match crate::handler::auth::session(api, &dto) {
        Some(current) if current.account.role >= needed => Ok(()),
        Some(_) => Err((
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({ "error": "forbidden" })),
        )
            .into_response()),
        None => Err((
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "authentication required" })),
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
    if let Err(response) = check_session(&api, &headers, Role::Viewer) {
        return response;
    }
    let mut broadcast = api.subscribe_events();
    let mut shutdown = api.subscribe_shutdown();
    let (tx, rx) = mpsc::channel(16);
    tokio::spawn(async move {
        if *shutdown.borrow() {
            return;
        }
        loop {
            tokio::select! {
                () = tx.closed() => break,
                _ = shutdown.changed() => break,
                received = broadcast.recv() => match received {
                    Ok(()) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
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
    if let Err(response) = check_session(&api, &headers, Role::Operator) {
        return response;
    }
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
        loop {
            tokio::select! {
                () = tx.closed() => break,
                _ = shutdown.changed() => break,
                next = reader.next_line() => match next {
                    Ok(Some(line)) => {
                        if line.trim().is_empty() {
                            continue;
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
