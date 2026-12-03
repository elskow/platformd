//! State files are written per-component: a change to one must not rewrite the
//! others. Without this, every sign-in rewrote `accounts.json` (all Argon2
//! hashes) and the whole audit log, which is the dominant cost under load.

use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::handler::route;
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

fn api(dir: &std::path::Path, auth: AuthState) -> platformd::context::Api {
    platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\naccounts = \"accounts.json\"\n\
             sessions = \"sessions.json\"\naudit = \"audit.json\"\n",
        )
        .expect("fixture: config parses"),
        dir.to_path_buf(),
        Arc::new(AtomicBool::new(false)),
        auth,
    )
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
    let mut guard = api.auth.write().expect("fixture: auth lock");
    let id = match guard.login("owner", "correct-horse-battery", platformd::unix_now()) {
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
    // The first persist has no baseline and writes everything.
    assert_eq!(route(&login_request("/"), &api).status, 200);
    assert!(
        dir.join("accounts.json").exists(),
        "fixture: baseline written"
    );
    // From then on a sign-in must touch sessions and audit only.
    std::fs::remove_file(dir.join("accounts.json")).expect("fixture: drop accounts");
    let response = route(&login_request("/"), &api);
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
    // Seed the files once, then delete sessions and make an audit-only change.
    let mut post = request("POST", "/api/reconcile");
    post.headers
        .insert("cookie".into(), format!("platformd_session={id}"));
    post.headers.insert("x-csrf-token".into(), csrf);
    std::fs::remove_file(dir.join("sessions.json")).ok();
    let response = route(&post, &api);
    assert_ne!(response.status, 403, "{}", response.body);
    assert!(
        !dir.join("sessions.json").exists(),
        "an audit-only change must not rewrite every session"
    );
}
