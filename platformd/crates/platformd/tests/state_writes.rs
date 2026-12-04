mod support;

use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::transport::Request;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn home(tag: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "platformd-state-writes-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("fixture: state home");
    path
}

fn api(dir: &std::path::Path, auth: AuthState) -> std::sync::Arc<platformd::context::Api> {
    std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\naccounts = \"accounts.json\"\n\
             sessions = \"sessions.json\"\naudit = \"audit.json\"\n",
        )
        .expect("fixture: config parses"),
        dir.to_path_buf(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

fn owner() -> AuthState {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    auth
}

fn request(method: &str, path: &str) -> Request {
    Request {
        method: method.to_string(),
        path: path.to_string(),
        query: BTreeMap::new(),
        headers: BTreeMap::new(),
        body: String::new(),
        client_ip: None,
    }
}

fn login(api: &platformd::context::Api) -> (String, String) {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut guard = api.auth.write().expect("fixture: auth lock");
    let id = match guard
        .login("owner", "correct-horse-battery", platformd::unix_now())
        .expect("the proof pool is initialized")
    {
        platformd::auth::LoginOutcome::Session(id) => id,
        other => panic!("expected a session, got {other:?}"),
    };
    let csrf = guard.issue_csrf(&id, platformd::unix_now());
    (id, csrf)
}

fn login_request(next: &str) -> Request {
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

#[test]
fn a_sign_in_does_not_rewrite_the_account_file() {
    let dir = home("login-accounts");
    let api = api(&dir, owner());

    assert_eq!(support::call(&api, &login_request("/")).status, 200);
    assert!(
        dir.join("accounts.json").exists(),
        "fixture: baseline written"
    );

    std::fs::remove_file(dir.join("accounts.json")).expect("fixture: drop accounts");
    let response = support::call(&api, &login_request("/"));
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        !dir.join("accounts.json").exists(),
        "a sign-in changes sessions and audit, not accounts"
    );
}

#[test]
fn an_audit_only_change_does_not_rewrite_the_session_file() {
    let dir = home("audit-sessions");
    let api = api(&dir, owner());
    let (id, csrf) = login(&api);

    let mut post = request("POST", "/api/reconcile");
    post.headers
        .insert("cookie".into(), format!("platformd_session={id}"));
    post.headers.insert("x-csrf-token".into(), csrf);
    std::fs::remove_file(dir.join("sessions.json")).ok();
    let response = support::call(&api, &post);
    assert_ne!(response.status, 403, "{}", response.body);
    assert!(
        !dir.join("sessions.json").exists(),
        "an audit-only change must not rewrite every session"
    );
}
