use platform_control::auth::{Accounts, AuthState, LoginOutcome, Role, Sessions};
use platform_control::handler::route;
use platform_control::transport::{Request, Response};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn request(method: &str, path: &str) -> Request {
    Request {
        method: method.to_string(),
        path: path.to_string(),
        query: BTreeMap::new(),
        headers: BTreeMap::new(),
        body: String::new(),
    }
}

fn request_with_cookie(method: &str, path: &str, cookie: &str) -> Request {
    let mut request = request(method, path);
    request
        .headers
        .insert("cookie".into(), format!("platformd_session={cookie}"));
    request
}

fn request_with_cookie_and_form(method: &str, path: &str, cookie: &str, body: &str) -> Request {
    let mut request = request_with_cookie(method, path, cookie);
    request.body = body.to_string();
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request
}

fn request_with_form(method: &str, path: &str, body: &str) -> Request {
    let mut request = request(method, path);
    request.body = body.to_string();
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request
}

fn session_of(outcome: LoginOutcome) -> String {
    match outcome {
        LoginOutcome::Session(id) => id,
        other => panic!("expected a session, got {other:?}"),
    }
}

fn api_with_owner() -> platform_control::context::Api {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .expect("bootstrap");
    build_api(auth)
}

fn build_api(auth: AuthState) -> platform_control::context::Api {
    platform_control::context::Api::new(
        platform_runtime::config::Config::parse("[paths]\nstate = \"state.json\"\n").unwrap(),
        std::env::temp_dir(),
        Arc::new(AtomicBool::new(false)),
        auth,
    )
}

#[test]
fn unclaimed_instance_sends_you_to_setup() {
    let api = build_api(AuthState::new(Accounts::default(), Sessions::default()));
    let response = route(&request("GET", "/"), &api);
    assert_eq!(response.status, 303);
    assert!(response
        .headers
        .iter()
        .any(|(name, value)| name == "Location" && value == "/auth/setup"));
}

#[test]
fn api_is_closed_without_a_session() {
    let api = api_with_owner();
    let response = route(&request("GET", "/api/apps"), &api);
    assert_eq!(response.status, 401);
    assert!(response.body.contains("sign in required"));
}

#[test]
fn dashboard_redirects_to_login_with_a_next_path() {
    let api = api_with_owner();
    let response = route(&request("GET", "/"), &api);
    assert_eq!(response.status, 303);
    let location = response
        .headers
        .iter()
        .find(|(name, _)| name == "Location")
        .map(|(_, value)| value.clone())
        .expect("Location header");
    assert!(location.starts_with("/auth/login?next="), "{location}");
}

#[test]
fn login_rejects_a_wrong_password() {
    let api = api_with_owner();
    let response = route(
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=wrong&next=/",
        ),
        &api,
    );
    assert_eq!(response.status, 200, "re-renders the form");
    assert!(response.body.contains("Invalid username or password"));
    assert!(!response
        .headers
        .iter()
        .any(|(name, _)| name == "Set-Cookie"));
}

#[test]
fn login_issues_a_session_for_valid_credentials() {
    let api = api_with_owner();
    let response = route(
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery&next=/",
        ),
        &api,
    );
    assert_eq!(response.status, 303);
    let cookie = response
        .headers
        .iter()
        .find(|(name, _)| name == "Set-Cookie")
        .map(|(_, value)| value.clone())
        .expect("session cookie");
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Lax"));
}

#[test]
fn a_valid_session_reaches_the_api() {
    let api = api_with_owner();
    let session = session_of(api.auth.lock().unwrap().login(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    ));
    let response = route(&request_with_cookie("GET", "/api/apps", &session), &api);
    assert_ne!(response.status, 401);
}

#[test]
fn viewer_cannot_operate() {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    auth.accounts
        .register(
            "viewer",
            "viewer-password",
            Role::Viewer,
            platform_control::unix_now(),
        )
        .unwrap();
    let session = session_of(auth.login("viewer", "viewer-password", platform_control::unix_now()));
    let api = build_api(auth);

    let read = route(&request_with_cookie("GET", "/api/apps", &session), &api);
    assert_eq!(read.status, 200);

    let write = route(
        &request_with_cookie("POST", "/api/reconcile", &session),
        &api,
    );
    assert_eq!(write.status, 403);
}

#[test]
fn only_owners_can_open_user_administration() {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    auth.accounts
        .register(
            "operator",
            "operator-password",
            Role::Operator,
            platform_control::unix_now(),
        )
        .unwrap();
    let session = session_of(auth.login(
        "operator",
        "operator-password",
        platform_control::unix_now(),
    ));
    let api = build_api(auth);

    let response = route(&request_with_cookie("GET", "/admin/users", &session), &api);
    assert_eq!(response.status, 403);
}

#[test]
fn open_redirect_is_refused() {
    let api = api_with_owner();
    let response = route(
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery&next=https://evil.example",
        ),
        &api,
    );
    let location = response
        .headers
        .iter()
        .find(|(name, _)| name == "Location")
        .map(|(_, value)| value.clone())
        .expect("Location");
    assert_eq!(location, "/", "off-site next must be dropped");
}

#[test]
fn registration_is_closed_by_default() {
    let api = api_with_owner();
    let response = route(&request("GET", "/auth/register"), &api);
    assert_eq!(response.status, 403);
}

#[test]
fn logout_clears_the_cookie() {
    let api = api_with_owner();
    let (session, csrf) = {
        let mut auth = api.auth.lock().unwrap();
        let session = session_of(auth.login(
            "owner",
            "correct-horse-battery",
            platform_control::unix_now(),
        ));
        let csrf = auth.issue_csrf(&session, platform_control::unix_now());
        (session, csrf)
    };
    let response = route(
        &request_with_cookie_and_form("POST", "/auth/logout", &session, &format!("csrf={csrf}")),
        &api,
    );
    assert_eq!(response.status, 303);
    let cookie = response
        .headers
        .iter()
        .find(|(name, _)| name == "Set-Cookie")
        .map(|(_, value)| value.clone())
        .expect("clearing cookie");
    assert!(cookie.contains("Max-Age=0"));
}

#[test]
fn setup_creates_the_first_owner() {
    let api = build_api(AuthState::new(Accounts::default(), Sessions::default()));
    let response = route(
        &request_with_form(
            "POST",
            "/auth/setup",
            "username=admin&password=first-owner-password&confirm=first-owner-password&next=/",
        ),
        &api,
    );
    assert_eq!(response.status, 303);
    assert!(api.auth.lock().unwrap().accounts.get("admin").is_some());
}

#[test]
fn setup_is_refused_once_an_owner_exists() {
    let api = api_with_owner();
    let response = route(
        &request_with_form(
            "POST",
            "/auth/setup",
            "username=sneaky&password=another-password&confirm=another-password",
        ),
        &api,
    );
    assert_eq!(response.status, 303);
    assert!(api.auth.lock().unwrap().accounts.get("sneaky").is_none());
}

#[test]
fn error_bodies_are_valid_json_with_escaped_messages() {
    let response = Response::error(500, "a\"b\\c\nd\x01e");
    let parsed: serde_json::Value =
        serde_json::from_str(&response.body).expect("error body must be valid JSON");
    assert_eq!(parsed["error"], "a\"b\\c\nd\u{1}e");
}

#[test]
fn created_users_are_written_to_disk() {
    let home = std::env::temp_dir().join(format!("platformd-persist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    let session = session_of(auth.login(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    ));
    let csrf = auth.issue_csrf(&session, platform_control::unix_now());
    let api = platform_control::context::Api::new(
        platform_runtime::config::Config::parse(
            "[paths]\nstate = \"state.json\"\naccounts = \"accounts.json\"\nsessions = \"sessions.json\"\n",
        )
        .unwrap(),
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    );

    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            &format!("username=bob&password=bob-password-123&csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);

    let stored = std::fs::read_to_string(home.join("accounts.json")).expect("accounts written");
    let parsed: serde_json::Value = serde_json::from_str(&stored).expect("valid JSON");
    assert!(
        parsed["users"]["bob"].is_object(),
        "bob must be persisted: {stored}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.join("accounts.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "accounts file must not be world readable");
    }
}

fn session_and_csrf(api: &platform_control::context::Api) -> (String, String) {
    let mut auth = api.auth.lock().unwrap();
    let session = session_of(auth.login(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    ));
    let csrf = auth.issue_csrf(&session, platform_control::unix_now());
    (session, csrf)
}

#[test]
fn a_form_without_a_csrf_token_is_refused() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            "username=bob&password=bob-password-123",
        ),
        &api,
    );
    assert_eq!(response.status, 403);
    assert!(api.auth.lock().unwrap().accounts.get("bob").is_none());
}

#[test]
fn a_foreign_csrf_token_is_refused() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            "username=bob&password=bob-password-123&csrf=not-a-real-token",
        ),
        &api,
    );
    assert_eq!(response.status, 403);
}

#[test]
fn repeated_failures_lock_the_account() {
    let api = api_with_owner();
    for _ in 0..platform_control::auth::limiter::MAX_ATTEMPTS {
        route(
            &request_with_form("POST", "/auth/login", "username=owner&password=wrong"),
            &api,
        );
    }
    let response = route(
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery",
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("Too many attempts"),
        "the correct password must still be refused while locked"
    );
}

#[test]
fn audit_records_are_written_for_logins_and_user_changes() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            &format!("username=carol&password=carol-password-123&csrf={csrf}"),
        ),
        &api,
    );
    let log = api.auth.lock().unwrap().audit.clone();
    assert!(
        log.recent(10)
            .iter()
            .any(|entry| entry.action.contains("created user")
                && entry.subject.as_deref() == Some("carol")),
        "audit must record the user creation: {log:?}"
    );
}

#[test]
fn account_page_requires_sign_in() {
    let api = api_with_owner();
    let response = route(&request("GET", "/account"), &api);
    assert_eq!(response.status, 303);
}

#[test]
fn audit_page_is_owner_only() {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    auth.accounts
        .register(
            "operator",
            "operator-password",
            Role::Operator,
            platform_control::unix_now(),
        )
        .unwrap();
    let session = session_of(auth.login(
        "operator",
        "operator-password",
        platform_control::unix_now(),
    ));
    let api = build_api(auth);
    let response = route(&request_with_cookie("GET", "/admin/audit", &session), &api);
    assert_eq!(response.status, 403);
}

#[test]
fn dashboard_reconcile_action_renders_a_notice() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form("POST", "/reconcile", &session, &format!("csrf={csrf}")),
        &api,
    );
    assert_eq!(response.status, 200, "body: {}", response.body);
    assert!(
        response.body.contains("Reconciled to generation")
            || response.body.contains("class=\"error\""),
        "the action must report an outcome: {}",
        response.body
    );
}

#[test]
fn dashboard_retry_action_requires_operator() {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    auth.accounts
        .register(
            "vieweruser",
            "viewer-password",
            Role::Viewer,
            platform_control::unix_now(),
        )
        .unwrap();
    let session = session_of(auth.login(
        "vieweruser",
        "viewer-password",
        platform_control::unix_now(),
    ));
    let csrf = auth.issue_csrf(&session, platform_control::unix_now());
    let api = build_api(auth);

    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/workloads/go-hello/retry",
            &session,
            &format!("csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(response.status, 403);
}
