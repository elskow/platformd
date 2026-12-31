use axum::{
    extract::{Path, Query, Request as HttpRequest, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response as HttpResponse},
};
use platform_domain::{Lifecycle, Name};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::auth::Role;
use crate::context::Api;
use crate::runtime::terminal::{
    spawn_container_shell,
    ws::{self},
    ShellKind, WinSize,
};

mod bridge;

const MAX_TERMINAL_SESSIONS: usize = 8;

static LIVE_TERMINALS: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug)]
struct TerminalSlot;

impl TerminalSlot {
    fn acquire() -> Option<Self> {
        let mut current = LIVE_TERMINALS.load(Ordering::Acquire);
        loop {
            if current >= MAX_TERMINAL_SESSIONS {
                return None;
            }
            match LIVE_TERMINALS.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(TerminalSlot),
                Err(next) => current = next,
            }
        }
    }
}

impl Drop for TerminalSlot {
    fn drop(&mut self) {
        LIVE_TERMINALS.fetch_sub(1, Ordering::AcqRel);
    }
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct TerminalQuery {
    shell: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

fn json_error(status: StatusCode, message: &str) -> HttpResponse {
    (status, axum::Json(serde_json::json!({ "error": message }))).into_response()
}

fn check_session(api: &Api, headers: &HeaderMap) -> Result<(String, String), HttpResponse> {
    let Some(id) = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|raw| {
            crate::auth::parse_cookie_value(Some(raw), crate::handler::auth::SESSION_COOKIE)
        })
    else {
        return Err(json_error(
            StatusCode::UNAUTHORIZED,
            "authentication required",
        ));
    };
    let Ok(guard) = api.auth.read() else {
        return Err(json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "session check failed",
        ));
    };
    let Some(account) = guard.account_for(id, crate::unix_now()) else {
        return Err(json_error(
            StatusCode::UNAUTHORIZED,
            "authentication required",
        ));
    };
    if account.disabled {
        return Err(json_error(
            StatusCode::UNAUTHORIZED,
            "authentication required",
        ));
    }
    if account.role < Role::Operator {
        return Err(json_error(StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok((id.to_string(), account.username.clone()))
}

fn extract_host_port(raw_url: &str) -> Option<&str> {
    let rest = raw_url
        .trim()
        .strip_prefix("https://")
        .or_else(|| raw_url.trim().strip_prefix("http://"))?;
    let host_port = rest.split('/').next()?.split('?').next()?;
    (!host_port.is_empty()).then_some(host_port)
}

fn check_origin(api: &Api, headers: &HeaderMap) -> Result<(), HttpResponse> {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return Err(json_error(StatusCode::FORBIDDEN, "missing Origin header"));
    };
    let Some(origin_host) = extract_host_port(origin) else {
        return Err(json_error(StatusCode::FORBIDDEN, "invalid Origin header"));
    };
    let matches_host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|host| host.trim().eq_ignore_ascii_case(origin_host));
    let matches_forwarded = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|host| {
            host.split(',')
                .next()
                .is_some_and(|first| first.trim().eq_ignore_ascii_case(origin_host))
        });
    let matches_public = api
        .config()
        .api
        .public_url
        .as_deref()
        .and_then(extract_host_port)
        .is_some_and(|public_host| public_host.eq_ignore_ascii_case(origin_host));

    if matches_host || matches_forwarded || matches_public {
        Ok(())
    } else {
        Err(json_error(StatusCode::FORBIDDEN, "origin mismatch"))
    }
}

fn header_contains_token(headers: &HeaderMap, name: header::HeaderName, token: &str) -> bool {
    headers
        .get_all(name)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|val| {
            val.split(',')
                .any(|part| part.trim().eq_ignore_ascii_case(token))
        })
}

fn check_ws_upgrade(headers: &HeaderMap) -> Result<String, HttpResponse> {
    let has_upgrade = header_contains_token(headers, header::UPGRADE, "websocket");
    let has_conn = header_contains_token(headers, header::CONNECTION, "upgrade");
    let valid_ver = headers
        .get("sec-websocket-version")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim() == "13");
    let Some(ws_key) = headers
        .get("sec-websocket-key")
        .and_then(|v| v.to_str().ok())
        .filter(|key| ws::is_valid_client_key(key))
    else {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "expected WebSocket upgrade",
        ));
    };
    if !has_upgrade || !has_conn || !valid_ver {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "expected WebSocket upgrade",
        ));
    }
    Ok(ws_key.trim().to_string())
}

pub(crate) async fn connect(
    State(api): State<Arc<Api>>,
    Path(raw_name): Path<String>,
    Query(query): Query<TerminalQuery>,
    headers: HeaderMap,
    request: HttpRequest,
) -> HttpResponse {
    let (session_id, username) = match check_session(&api, &headers) {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    if let Err(response) = check_origin(&api, &headers) {
        return response;
    }
    let ws_key = match check_ws_upgrade(&headers) {
        Ok(key) => key,
        Err(response) => return response,
    };
    let name = match Name::new(&raw_name) {
        Ok(name) => name,
        Err(err) => return json_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    let shell = match ShellKind::parse(query.shell.as_deref()) {
        Ok(shell) => shell,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, &msg),
    };
    let size = WinSize::clamped(query.cols.unwrap_or(80), query.rows.unwrap_or(24));

    let fleet = match api.fleet() {
        Ok(fleet) => fleet,
        Err(err) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &err),
    };
    if !fleet.apps.iter().any(|app| app.name == name) {
        return json_error(StatusCode::NOT_FOUND, &format!("no app named {name}"));
    }
    let state = match api.store.load_shared(api.state_path_ref()) {
        Ok(state) => state,
        Err(err) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &err.to_string()),
    };
    let running = state
        .workloads
        .get(name.as_str())
        .is_some_and(|w| w.lifecycle == Lifecycle::Running);
    if !running {
        return json_error(StatusCode::CONFLICT, &format!("app {name} is not running"));
    }

    let Some(slot) = TerminalSlot::acquire() else {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "too many active terminal sessions",
        );
    };

    let podman_bin = api.projects.podman_bin().to_string();
    let app_for_spawn = name.clone();
    let session = match tokio::task::spawn_blocking(move || {
        spawn_container_shell(&podman_bin, &app_for_spawn, shell, size)
    })
    .await
    {
        Ok(Ok(session)) => session,
        Ok(Err(err)) => return json_error(StatusCode::SERVICE_UNAVAILABLE, &err),
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "failed to spawn terminal worker",
            );
        }
    };

    if let Ok(mut auth) = api.auth.write() {
        auth.audit.record(
            &username,
            "opened terminal",
            Some(name.as_str()),
            Some(shell.label()),
            crate::unix_now(),
        );
    }
    let persist_api = Arc::clone(&api);
    if tokio::task::spawn_blocking(move || crate::handler::auth::persist(&persist_api))
        .await
        .is_err()
    {
        session.shutdown();
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed to persist terminal audit",
        );
    }

    let accept = ws::accept_key(&ws_key);
    let on_upgrade = hyper::upgrade::on(request);
    let mut response = HttpResponse::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::UPGRADE, HeaderValue::from_static("websocket"))
        .header(header::CONNECTION, HeaderValue::from_static("Upgrade"))
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "upgrade failed"));
    if let Ok(val) = HeaderValue::from_str(&accept) {
        response.headers_mut().insert("sec-websocket-accept", val);
    }

    tokio::spawn(bridge::run(
        api, session_id, name, shell, on_upgrade, session, slot,
    ));
    response
}
