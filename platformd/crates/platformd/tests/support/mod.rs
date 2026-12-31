#![allow(
    dead_code,
    reason = "shared support is compiled into every test binary, each using its own subset"
)]

use platformd::auth::{Accounts, AuthState, LoginOutcome, Sessions};
use platformd::context::Api;
use platformd::transport::{Request, Response};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock};

fn to_http(request: &Request) -> axum::extract::Request {
    let query = if request.query.is_empty() {
        String::new()
    } else {
        let pairs: Vec<String> = request
            .query
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!("?{}", pairs.join("&"))
    };
    let mut built = axum::http::Request::builder()
        .method(request.method.as_str())
        .uri(format!("{}{query}", request.path));
    for (name, value) in &request.headers {
        built = built.header(name.as_str(), value.as_str());
    }
    let mut built = built
        .body(axum::body::Body::from(request.body.clone()))
        .expect("test request");
    built
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            0,
        ))));
    built
}

fn from_http(response: &axum::response::Response, body: &bytes::Bytes) -> Response {
    let status = response.status().as_u16();
    let content_type = match response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
    {
        "text/html; charset=utf-8" => "text/html; charset=utf-8",
        "application/json" => "application/json",
        "application/javascript; charset=utf-8" => "application/javascript; charset=utf-8",
        "text/css; charset=utf-8" => "text/css; charset=utf-8",
        "text/plain; charset=utf-8" => "text/plain; charset=utf-8",
        "image/svg+xml" => "image/svg+xml",
        "font/woff2" => "font/woff2",
        "text/event-stream" => "text/event-stream",
        _ => "application/octet-stream",
    };
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            let name = match name.as_str() {
                "location" => "Location".to_string(),
                "set-cookie" => "Set-Cookie".to_string(),
                "cache-control" => "Cache-Control".to_string(),
                other => other.to_string(),
            };
            (name, value.to_str().unwrap_or_default().to_string())
        })
        .collect();
    Response {
        status,
        content_type,
        body: String::from_utf8_lossy(body).into_owned().into(),
        headers,
    }
}

const CONFIG: &str = "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n";
const CONFIG_DNS: &str = "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n[dns]\nsuffix = \"helmyl.com\"\n";
const CONFIG_FILES: &str = "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\naccounts = \"accounts.json\"\nsessions = \"sessions.json\"\naudit = \"audit.json\"\n";
const CONFIG_ACCOUNTS: &str = "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\naccounts = \"accounts.json\"\nsessions = \"sessions.json\"\n";

pub(crate) fn request(method: &str, path: &str) -> Request {
    Request {
        method: method.to_string(),
        path: path.to_string(),
        query: std::collections::BTreeMap::new(),
        headers: std::collections::BTreeMap::from([("host".into(), "127.0.0.1".into())]),
        body: String::new(),
        client_ip: None,
    }
}

pub(crate) fn with_cookie(mut request: Request, session: &str) -> Request {
    request
        .headers
        .insert("cookie".into(), format!("platformd_session={session}"));
    request
}

pub(crate) fn request_with_cookie(method: &str, path: &str, cookie: &str) -> Request {
    with_cookie(request(method, path), cookie)
}

pub(crate) fn with_csrf_header(mut request: Request, token: &str) -> Request {
    request
        .headers
        .insert("x-csrf-token".into(), token.to_string());
    request
}

pub(crate) fn request_with_form(method: &str, path: &str, body: &str) -> Request {
    let mut request = request(method, path);
    request.body = body.to_string();
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request
}

pub(crate) fn request_with_cookie_and_form(
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> Request {
    let mut request = request_with_cookie(method, path, cookie);
    request.body = body.to_string();
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request
}

pub(crate) fn json_request(
    method: &str,
    path: &str,
    body: &str,
    session: &str,
    csrf: &str,
) -> Request {
    let mut request = with_csrf_header(request(method, path), csrf);
    request
        .headers
        .insert("content-type".into(), "application/json".into());
    request.body = body.to_string();
    with_cookie(request, session)
}

#[cfg(target_os = "macos")]
pub(crate) fn temp_base() -> PathBuf {
    // macOS per-user temp paths exceed the 104-byte Unix socket sun_path limit.
    PathBuf::from("/tmp")
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn temp_base() -> PathBuf {
    std::env::temp_dir()
}

pub(crate) fn home(prefix: &str, tag: Option<&str>) -> PathBuf {
    let name = match tag {
        Some(tag) => format!("{prefix}-{}-{tag}", std::process::id()),
        None => format!("{prefix}-{}", std::process::id()),
    };
    let path = temp_base().join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("fixture: state home");
    path
}

pub(crate) fn shared_home(prefix: &str) -> PathBuf {
    let path = temp_base().join(format!("{prefix}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&path);
    path
}

pub(crate) fn owner() -> AuthState {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    auth
}

pub(crate) fn empty_auth() -> AuthState {
    AuthState::new(Accounts::default(), Sessions::default())
}

fn sign_in(auth: &mut AuthState) -> String {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    match auth
        .login("owner", "correct-horse-battery", platformd::unix_now())
        .expect("the proof pool is initialized")
    {
        LoginOutcome::Session(id) => id,
        other => panic!("expected a session, got {other:?}"),
    }
}

pub(crate) fn login_state(auth: &mut AuthState) -> (String, String) {
    let id = sign_in(auth);
    let csrf = auth.issue_csrf(&id, platformd::unix_now());
    (id, csrf)
}

pub(crate) fn session(api: &Api) -> String {
    sign_in(&mut api.auth.write().expect("fixture: auth lock"))
}

pub(crate) fn login(api: &Api) -> (String, String) {
    login_state(&mut api.auth.write().expect("fixture: auth lock"))
}

pub(crate) fn signed_in(api: &Api, path: &str) -> Request {
    with_cookie(request("GET", path), &session(api))
}

pub(crate) fn login_request(next: &str) -> Request {
    let mut request = request("POST", "/api/auth/login");
    request.body = serde_json::json!({
        "username": "owner",
        "password": "correct-horse-battery",
        "next": next,
    })
    .to_string();
    request
        .headers
        .insert("content-type".into(), "application/json".into());
    request
}

fn api_with_config(home: impl Into<PathBuf>, auth: AuthState, config: &str) -> Arc<Api> {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let home = home.into();
    let _ = std::fs::create_dir_all(&home);
    Arc::new(Api::new(
        platformd::runtime::config::Config::parse(config).expect("fixture: default config parses"),
        home,
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

pub(crate) fn api(home: impl Into<PathBuf>, auth: AuthState) -> Arc<Api> {
    api_with_config(home, auth, CONFIG)
}

pub(crate) fn api_with_auth(auth: AuthState, home: impl Into<PathBuf>) -> Arc<Api> {
    api_with_config(home, auth, CONFIG_DNS)
}

pub(crate) fn api_with_files(home: impl Into<PathBuf>, auth: AuthState) -> Arc<Api> {
    api_with_config(home, auth, CONFIG_FILES)
}

pub(crate) fn api_with_accounts(home: impl Into<PathBuf>, auth: AuthState) -> Arc<Api> {
    api_with_config(home, auth, CONFIG_ACCOUNTS)
}

pub(crate) fn api_with_owner(home: impl Into<PathBuf>) -> Arc<Api> {
    api(home, owner())
}

pub(crate) fn call(api: &Arc<Api>, request: impl std::borrow::Borrow<Request>) -> Response {
    use tower::ServiceExt;
    static RT: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime")
    });
    RT.block_on(async {
        let app = platformd::server::app(Arc::clone(api));
        let response = app
            .oneshot(to_http(request.borrow()))
            .await
            .expect("infallible router");
        let (parts, body) = response.into_parts();
        let bytes = http_body_util::BodyExt::collect(body)
            .await
            .expect("response body")
            .to_bytes();
        from_http(
            &axum::response::Response::from_parts(parts, axum::body::Body::empty()),
            &bytes,
        )
    })
}
