use axum::extract::{Request, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine as _;
use platformd::runtime::projects::{Github, GithubError, GithubSettings};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const TEST_KEY: &str = r"-----BEGIN PRIVATE KEY-----
MIIEvAIBADANBgkqhkiG9w0BAQEFAASCBKYwggSiAgEAAoIBAQCxbEPoaLr0QHyK
7FlejTo8fQz/FOkJH2ETr1O+AYPnk6+y4rmdiu69J0eJ4cFDUvfWLf15T8ouJmSL
eZOQgVb1NBn9GEYGQ8f4r1eVEveso6czau6WA8BqMGfv3G0EOtoeQ4qDKKANW61d
LkZUWOunACEzHMDPrWbVBfE0pc9e50gxPIP7pEV13LbH/mj39E9RRdFaQ3zuYPvt
0c1hPbliJz3yk5G6eh/UOVxkLe3qU21zOo7bMV0DoBDW8gWOabzJj6cQgOgkuqDc
SUbYNCRs6si04EbOd2lm0d9TjEjh8zYRVHigWe6EN47fMHKuThy0adkAReKVXvdu
l/ATe28TAgMBAAECggEAGAwciCY/G1aXisd4tXVe106mXExxPr30t75OaLURM79d
/lj3NNXdKzYPtC3XtqWgLHS/TkSfmpxe3v3zdOU9lq52d0oQSPkW5CtKgPdj1Q+5
XHa52mCtIQy+iabOqoFviXqODjOLaJlsaJzFBi78gai61zqmcioxLd5IUGJzi4vY
d/xjqBTJzBftN6MzT2GwW56+ubun3/Z4FMEp+d6WUDT/y8jnlPrRXZmBzRtpQojg
qWHXXNzmcUCw67kmGJ87cZd44eowcWmvk41ejhT7PypNJ28xxvhwtNP9Gq3jr4JE
0BkFMVxz5XTpyN5L0gzb1WhpRJOT9oYklo7t+M57wQKBgQD0n2PBrroHCBncQpKl
IR2ubJBetIi4eZq46A64dpKI14UySJJhh071morxdpvcwGI4rJx/Jcgs7qW30YXt
yWZjutNK3Qb8zTPyTsNPCnl3M5BF/tdlDwLm+Hw2TEDZQdSugzmTMaN/UFgyXJR7
m2r26yJdf9A+6jGUop4/1mC7BwKBgQC5rMJdzPDMlTbddEVAzlE3whLVnw0vaMGS
jNXLNAxALXey88Obs9ReKpyuhb6cyh7rPQ3JCl181dQ+Em2AKbES8XKCW4FiDda8
KKAdSSGfWQLZgX69mkVUoMTjjXjTr+7oyKc7hFaF5XVTMq3QVFjfK0yXy0CYO9UR
bURWLHPMlQKBgDNtdvl3FGD6EQW/cTkKF0VeSZO/fKbb2e1ZzA53zyK5vKTvoOak
HbOAxAkzmFz2jS/BCj2o4cagfXKBuBhfqQj6dAVfJmLreSpN6L2rRBINYx10EDCM
0V1hjCuWKGQEdQQjTm1lmCvh5kjgMc8yw3AZyuXBQzSW48mNzps5JKjtAoGABbP9
wF3UI6SNq92vZt8vdXP7mh4pjIQ+Nd8njfdKTQpYe+Gq53RtmHrclyu6gBxhOL6G
Vt9/oZ77xvBP9rjRHJDYAJMI9VcRenQQ/vVJGBjm0oF8wBwl9wR9J7QnuvDTeMj5
AgX9ll1G7khHOHfuxuQQlTUEBekIkWF20OLKp8UCgYBvXAFPjFVzZOX8SkUpWdh4
IczOS5iGPgCmju54S3xJuEXOUIoWk2rfPtQQKWhZ9wu7FeAJWg6KhCPVinpkHg48
78laAoi4p1TtI1pQxY38G09xTIeGBlyZ+ZGc8q6f6uwLCjDNKnmEQruGKfb1m/89
vPaUkcnycy7My6F/xI3gqA==
-----END PRIVATE KEY-----
";

#[derive(Debug, Clone)]
struct Seen {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
}

#[derive(Debug)]
struct Stub {
    requests: Mutex<Vec<Seen>>,
    unauthorized: bool,
}

async fn handle(State(state): State<Arc<Stub>>, request: Request) -> Response {
    let method = request.method().as_str().to_string();
    let path = request
        .uri()
        .path_and_query()
        .map_or_else(String::new, |query| query.as_str().to_string());
    let headers: BTreeMap<String, String> = request
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_string(), value.to_string()))
        })
        .collect();
    state.requests.lock().expect("test value").push(Seen {
        method: method.clone(),
        path: path.clone(),
        headers,
    });
    if state.unauthorized {
        return (axum::http::StatusCode::UNAUTHORIZED, "{}").into_response();
    }
    if method == "GET" && path == "/app/installations" {
        return Json(json!([
            {"id": 1, "account": {"login": "acme"}},
            {"id": 2, "account": {"login": "other"}}
        ]))
        .into_response();
    }
    if method == "POST"
        && path.starts_with("/app/installations/")
        && path.ends_with("/access_tokens")
    {
        return Json(json!({
            "token": "ghs_test_token",
            "expires_at": "2030-01-01T00:00:00Z"
        }))
        .into_response();
    }
    if method == "GET" && path == "/installation/repositories?per_page=100" {
        return Json(json!({
            "repositories": [
                {"full_name": "acme/site", "default_branch": "main"}
            ]
        }))
        .into_response();
    }
    if method == "GET" && path.ends_with("/branches?per_page=100") {
        return Json(json!([
            {"name": "main"},
            {"name": "feature/x"}
        ]))
        .into_response();
    }
    if method == "GET" && path.contains("/branches/") {
        return Json(json!({"commit": {"sha": "abc123"}})).into_response();
    }
    (axum::http::StatusCode::NOT_FOUND, "{}").into_response()
}

#[derive(Clone, Copy)]
enum StubMode {
    Healthy,
    Unauthorized,
}

async fn stub(mode: StubMode) -> (Arc<Stub>, String) {
    let state = Arc::new(Stub {
        requests: Mutex::new(Vec::new()),
        unauthorized: matches!(mode, StubMode::Unauthorized),
    });
    let app = axum::Router::new()
        .fallback(handle)
        .with_state(Arc::clone(&state));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("stub address");
    let _handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (state, format!("http://{address}"))
}

fn settings(app_id: u64) -> GithubSettings {
    GithubSettings {
        app_id,
        slug: "platformd-test".to_string(),
        private_key_pem: TEST_KEY.to_string(),
        installation_id: Some(1),
        webhook_secret: None,
    }
}

fn bearer_token(authorization: &str) -> &str {
    authorization
        .strip_prefix("Bearer ")
        .expect("bearer authorization")
}

fn jwt_json(segment: &str) -> Value {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(segment)
        .expect("jwt base64");
    serde_json::from_slice(&bytes).expect("jwt json")
}

fn jwt_header(token: &str) -> Value {
    jwt_json(token.split('.').next().expect("jwt header"))
}

fn jwt_claims(token: &str) -> Value {
    jwt_json(token.split('.').nth(1).expect("jwt claims"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn installations_request_carries_an_rs256_app_jwt() {
    let (state, base) = stub(StubMode::Healthy).await;
    let github = Github::with_api_base(base);
    let settings = settings(1234);
    let installations = github.installations(&settings).expect("installations");
    assert_eq!(installations.len(), 2);
    assert_eq!(installations[0].account, "acme");
    assert_eq!(installations[0].id, 1);
    let seen = state.requests.lock().expect("test value");
    let request = seen
        .iter()
        .find(|request| request.path == "/app/installations")
        .expect("installations request");
    let token = bearer_token(request.headers.get("authorization").expect("authorization"));
    assert_eq!(jwt_header(token)["alg"], json!("RS256"));
    let claims = jwt_claims(token);
    assert_eq!(claims["iss"], json!(1234));
    assert!(
        claims["exp"].as_u64().expect("test value") > claims["iat"].as_u64().expect("test value")
    );
    assert_eq!(
        Github::install_url(&settings),
        "https://github.com/apps/platformd-test/installations/new"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn access_token_requests_carry_the_app_jwt_and_tokens_are_cached() {
    let (state, base) = stub(StubMode::Healthy).await;
    let github = Github::with_api_base(base);
    let settings = settings(77);
    let first = github.repos(&settings, 9).expect("repos");
    let second = github.repos(&settings, 9).expect("repos again");
    assert_eq!(first, second);
    assert_eq!(first[0].full_name, "acme/site");
    assert_eq!(first[0].default_branch, "main");
    let seen = state.requests.lock().expect("test value");
    let token_requests: Vec<&Seen> = seen
        .iter()
        .filter(|request| request.method == "POST" && request.path.ends_with("/access_tokens"))
        .collect();
    assert_eq!(token_requests.len(), 1);
    assert_eq!(token_requests[0].path, "/app/installations/9/access_tokens");
    let token = bearer_token(
        token_requests[0]
            .headers
            .get("authorization")
            .expect("test value"),
    );
    assert_eq!(jwt_header(token)["alg"], json!("RS256"));
    assert_eq!(jwt_claims(token)["iss"], json!(77));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn branch_paths_keep_slashes_escaped() {
    let (state, base) = stub(StubMode::Healthy).await;
    let github = Github::with_api_base(base);
    let settings = settings(5);
    let sha = github
        .resolve_branch(&settings, 1, "acme/site", "feature/x")
        .expect("branch");
    assert_eq!(sha, "abc123");
    let branches = github
        .branches(&settings, 1, "acme/site")
        .expect("branches");
    assert_eq!(branches, vec!["main".to_string(), "feature/x".to_string()]);
    let seen = state.requests.lock().expect("test value");
    assert!(seen
        .iter()
        .any(|request| request.path == "/repos/acme/site/branches/feature%2Fx"));
    assert!(seen
        .iter()
        .any(|request| request.path == "/repos/acme/site/branches?per_page=100"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unauthorized_status_maps_to_unauthorized() {
    let (_state, base) = stub(StubMode::Unauthorized).await;
    let github = Github::with_api_base(base);
    let result = github.installations(&settings(1));
    assert_eq!(result, Err(GithubError::Unauthorized));
}

#[test]
fn a_missing_settings_file_loads_none() {
    let path = std::env::temp_dir().join(format!(
        "platformd-github-missing-{}-settings.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    assert!(Github::load(&path).expect("test value").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_private_key_never_reaches_debug_output_or_requests() {
    let (state, base) = stub(StubMode::Healthy).await;
    let github = Github::with_api_base(base);
    let settings = settings(42);
    let installations = github.installations(&settings).expect("installations");
    let repos = github.repos(&settings, 1).expect("repos");
    let marker = TEST_KEY.lines().nth(2).expect("key body").to_string();
    let rendered = format!("{settings:?} {github:?} {installations:?} {repos:?}");
    assert!(!rendered.contains(&marker));
    let seen = state.requests.lock().expect("test value");
    for request in seen.iter() {
        for value in request.headers.values() {
            assert!(!value.contains(&marker));
        }
    }
}
