use platformd::auth::{Accounts, AuthState, LoginOutcome, Role, Sessions};
use platformd::transport::{Request, Response};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

mod support;
use support::call;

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

fn location_of(response: &Response) -> String {
    response
        .headers
        .iter()
        .find(|(name, _)| name == "Location")
        .map(|(_, value)| value.clone())
        .expect("Location header")
}

fn flash_of(response: &Response) -> (Option<String>, Option<String>) {
    let location = location_of(response);
    let query = location.split_once('?').map_or_default(|(_, rest)| rest);
    let query = query.split('#').next().unwrap_or_default();
    let pairs = platformd::transport::protocol::parse_pairs(query);
    (pairs.get("notice").cloned(), pairs.get("error").cloned())
}

fn last_commit(home: &std::path::Path) -> String {
    let out = std::process::Command::new("git")
        .current_dir(home)
        .args(["log", "-1", "--pretty=%s"])
        .output()
        .expect("git log");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn session_of(outcome: LoginOutcome) -> String {
    match outcome {
        LoginOutcome::Session(id) => id,
        other => panic!("expected a session, got {other:?}"),
    }
}

fn api_with_owner() -> std::sync::Arc<platformd::context::Api> {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    build_api(auth)
}

fn build_api(auth: AuthState) -> std::sync::Arc<platformd::context::Api> {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n",
        )
        .expect("fixture: default config parses"),
        std::env::temp_dir(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

#[test]
fn unclaimed_instance_sends_you_to_setup() {
    let api = build_api(AuthState::new(Accounts::default(), Sessions::default()));
    let response = call(&api, &request("GET", "/"));
    assert_eq!(response.status, 303);
    assert!(response
        .headers
        .iter()
        .any(|(name, value)| name == "Location" && value == "/auth/setup"));
}

#[test]
fn api_is_closed_without_a_session() {
    let api = api_with_owner();
    let response = call(&api, &request("GET", "/api/apps"));
    assert_eq!(response.status, 401);
    assert!(response.body.contains("sign in required"));
}

#[test]
fn dashboard_redirects_to_login_with_a_next_path() {
    let api = api_with_owner();
    let response = call(&api, &request("GET", "/"));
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
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=wrong&next=/",
        ),
    );
    assert_eq!(response.status, 303, "sends the browser back to the form");
    let location = location_of(&response);
    assert!(
        location.starts_with("/auth/login?") && location.contains("error="),
        "the message travels in the redirect: {location}"
    );
    assert!(
        location.contains("Invalid"),
        "the refusal is named: {location}"
    );
    assert!(
        !response
            .headers
            .iter()
            .any(|(name, _)| name == "Set-Cookie"),
        "a wrong password sets no cookie"
    );
}

#[test]
fn login_issues_a_session_for_valid_credentials() {
    let api = api_with_owner();
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery&next=/",
        ),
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
    let session = session_of(
        api.auth
            .write()
            .unwrap()
            .login("owner", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let response = call(&api, &request_with_cookie("GET", "/api/apps", &session));
    assert_ne!(response.status, 401);
}

#[test]
fn viewer_cannot_operate() {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    auth.accounts
        .register(
            "viewer",
            "viewer-password",
            Role::Viewer,
            platformd::unix_now(),
        )
        .unwrap();
    let session = session_of(
        auth.login("viewer", "viewer-password", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let csrf = auth.issue_csrf(&session, platformd::unix_now());
    let api = build_api(auth);

    let read = call(&api, &request_with_cookie("GET", "/api/apps", &session));
    assert_eq!(read.status, 200, "{}", read.body);

    let mut write = request_with_cookie("POST", "/api/reconcile", &session);
    write.headers.insert("x-csrf-token".into(), csrf);
    let write = call(&api, &write);
    assert_eq!(write.status, 403);
}

#[test]
fn only_owners_can_open_user_administration() {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    auth.accounts
        .register(
            "operator",
            "operator-password",
            Role::Operator,
            platformd::unix_now(),
        )
        .unwrap();
    let session = session_of(
        auth.login("operator", "operator-password", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let api = build_api(auth);

    let response = call(&api, &request_with_cookie("GET", "/admin/users", &session));
    assert_eq!(response.status, 403);
}

#[test]
fn open_redirect_is_refused() {
    let api = api_with_owner();
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery&next=https://evil.example",
        ),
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
    let response = call(&api, &request("GET", "/auth/register"));
    assert_eq!(response.status, 403);
}

#[test]
fn logout_clears_the_cookie() {
    let api = api_with_owner();
    let (session, csrf) = {
        let mut auth = api.auth.write().unwrap();
        let session = session_of(
            auth.login("owner", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
        );
        let csrf = auth.issue_csrf(&session, platformd::unix_now());
        (session, csrf)
    };
    let response = call(
        &api,
        &request_with_cookie_and_form("POST", "/auth/logout", &session, &format!("csrf={csrf}")),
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
fn a_sign_out_is_audited_as_a_sign_out_and_drops_the_token() {
    let api = api_with_owner();
    let (session, csrf) = {
        let mut auth = api.auth.write().unwrap();
        let session = session_of(
            auth.login("owner", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
        );
        let csrf = auth.issue_csrf(&session, platformd::unix_now());
        (session, csrf)
    };
    let response = call(
        &api,
        &request_with_cookie_and_form("POST", "/auth/logout", &session, &format!("csrf={csrf}")),
    );
    assert_eq!(response.status, 303);
    let auth = api.auth.read().unwrap();
    let actions: Vec<&str> = auth
        .audit
        .recent(10)
        .iter()
        .map(|e| e.action.as_str())
        .collect();
    assert!(
        actions.contains(&"signed out"),
        "a sign-out must be audited as one, got {actions:?}"
    );
    assert!(
        !actions.contains(&"session expired"),
        "a sign-out is not an expiry, got {actions:?}"
    );
    assert!(
        !auth.csrf_valid(&csrf, &session, platformd::unix_now()),
        "the token must die with the session"
    );
}

#[test]
fn the_api_logout_answers_json_and_clears_the_cookie() {
    let api = api_with_owner();
    let (session, csrf) = {
        let mut auth = api.auth.write().unwrap();
        let session = session_of(
            auth.login("owner", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
        );
        let csrf = auth.issue_csrf(&session, platformd::unix_now());
        (session, csrf)
    };

    let mut request = request_with_cookie("POST", "/api/auth/logout", &session);
    request.headers.insert("x-csrf-token".into(), csrf);
    let response = call(&api, &request);

    assert_eq!(
        response.status, 200,
        "the console needs a JSON body, not a 303 it would read as signed-out: {}",
        response.body
    );
    assert_eq!(response.content_type, "application/json");
    assert!(response.body.contains("/auth/login"), "{}", response.body);
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Set-Cookie" && value.contains("Max-Age=0")),
        "the cookie is cleared server-side: {:?}",
        response.headers
    );

    let after = call(&api, &request_with_cookie("GET", "/api/session", &session));
    assert_eq!(
        after.status, 401,
        "the session is gone, not just the cookie"
    );
}

#[test]
fn the_api_logout_refuses_a_cross_origin_post() {
    let api = api_with_owner();
    let (session, csrf) = {
        let mut auth = api.auth.write().unwrap();
        let session = session_of(
            auth.login("owner", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
        );
        let csrf = auth.issue_csrf(&session, platformd::unix_now());
        (session, csrf)
    };
    let mut request = request_with_cookie("POST", "/api/auth/logout", &session);
    request.headers.insert("x-csrf-token".into(), csrf);
    request
        .headers
        .insert("host".into(), "console.example.com".into());
    request
        .headers
        .insert("origin".into(), "https://evil.example.com".into());
    let response = call(&api, &request);
    assert_eq!(response.status, 403, "{}", response.body);
    let still_there = call(&api, &request_with_cookie("GET", "/api/session", &session));
    assert_eq!(
        still_there.status, 200,
        "the session survives a refused origin"
    );
}

#[test]
fn the_api_logout_refuses_a_tokenless_request() {
    let api = api_with_owner();
    let (session, ()) = {
        let mut auth = api.auth.write().unwrap();
        let session = session_of(
            auth.login("owner", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
        );
        (session, ())
    };
    let response = call(
        &api,
        &request_with_cookie("POST", "/api/auth/logout", &session),
    );
    assert_eq!(response.status, 403, "{}", response.body);
    let still_there = call(&api, &request_with_cookie("GET", "/api/session", &session));
    assert_eq!(
        still_there.status, 200,
        "a refused logout must not end the session"
    );
}

#[test]
fn setup_creates_the_first_owner() {
    let api = build_api(AuthState::new(Accounts::default(), Sessions::default()));
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/setup",
            "username=admin&password=first-owner-password&confirm=first-owner-password&next=/",
        ),
    );
    assert_eq!(response.status, 303);
    assert!(api.auth.write().unwrap().accounts.get("admin").is_some());
}

#[test]
fn setup_is_refused_once_an_owner_exists() {
    let api = api_with_owner();
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/setup",
            "username=sneaky&password=another-password&confirm=another-password",
        ),
    );
    assert_eq!(response.status, 303);
    assert!(api.auth.write().unwrap().accounts.get("sneaky").is_none());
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

    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    let session = session_of(
        auth.login("owner", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let csrf = auth.issue_csrf(&session, platformd::unix_now());
    let api = std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\naccounts = \"accounts.json\"\nsessions = \"sessions.json\"\n",
        )
        .unwrap(),
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ));

    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            &format!("username=bob&password=bob-password-123&csrf={csrf}"),
        ),
    );
    assert_eq!(response.status, 303);
    assert_eq!(flash_of(&response).0.as_deref(), Some("Created bob."));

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

fn session_and_csrf(api: &platformd::context::Api) -> (String, String) {
    let mut auth = api.auth.write().expect("fixture: auth lock");
    let session = session_of(
        auth.login("owner", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let csrf = auth.issue_csrf(&session, platformd::unix_now());
    (session, csrf)
}

#[test]
fn a_form_without_a_csrf_token_is_refused() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            "username=bob&password=bob-password-123",
        ),
    );
    assert_eq!(response.status, 403);
    assert!(api.auth.write().unwrap().accounts.get("bob").is_none());
}

#[test]
fn a_foreign_csrf_token_is_refused() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            "username=bob&password=bob-password-123&csrf=not-a-real-token",
        ),
    );
    assert_eq!(response.status, 403);
}

#[test]
fn repeated_failures_lock_the_account() {
    let api = api_with_owner();
    for _ in 0..platformd::auth::limiter::MAX_ATTEMPTS {
        call(
            &api,
            &request_with_form("POST", "/auth/login", "username=owner&password=wrong"),
        );
    }
    let response = call(
        &api,
        &request_with_form(
            "POST",
            "/auth/login",
            "username=owner&password=correct-horse-battery",
        ),
    );
    assert_eq!(response.status, 303, "the shell redirects with the reason");
    assert!(
        !response.headers.iter().any(|(n, _)| n == "Set-Cookie"),
        "the correct password must still be refused while locked: {:?}",
        response.headers
    );
}

#[test]
fn audit_records_are_written_for_logins_and_user_changes() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/create",
            &session,
            &format!("username=carol&password=carol-password-123&csrf={csrf}"),
        ),
    );
    let log = api.auth.write().unwrap().audit.clone();
    assert!(
        log.recent(10)
            .iter()
            .any(|entry| entry.action.contains("created user")
                && entry.subject.as_deref() == Some("carol")),
        "audit must record the user creation: {log:?}"
    );
}

#[test]
fn audit_page_is_owner_only() {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    auth.accounts
        .register(
            "operator",
            "operator-password",
            Role::Operator,
            platformd::unix_now(),
        )
        .unwrap();
    let session = session_of(
        auth.login("operator", "operator-password", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let api = build_api(auth);
    let response = call(&api, &request_with_cookie("GET", "/admin/audit", &session));
    assert_eq!(response.status, 403);
}

#[test]
fn dashboard_retry_action_requires_operator() {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    auth.accounts
        .register(
            "vieweruser",
            "viewer-password",
            Role::Viewer,
            platformd::unix_now(),
        )
        .unwrap();
    let session = session_of(
        auth.login("vieweruser", "viewer-password", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let csrf = auth.issue_csrf(&session, platformd::unix_now());
    let api = build_api(auth);

    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/workloads/go-hello/retry",
            &session,
            &format!("csrf={csrf}"),
        ),
    );
    assert_eq!(response.status, 403);
}

fn wizard_home(tag: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("platform-wizard-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("fixture: wizard home");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&home)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(home.join("apps.yaml"), "apps: []\n").expect("fixture: seed apps.yaml");
    git(&["add", "-A"]);
    git(&["commit", "-qm", "first"]);
    home
}

fn wizard_api(home: &std::path::Path) -> std::sync::Arc<platformd::context::Api> {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n",
        )
        .expect("fixture: default config parses"),
        home,
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

fn wizard_body(csrf: &str, db_port: &str) -> String {
    let digest = "sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
    format!(
        "csrf={csrf}&deployment=shop\
        &members[0][preset]=\
        &members[0][name]=shop-web&members[0][kind]=web&members[0][health]=http&members[0][profile]=go\
        &members[0][image]=example.com/shop/web:1@{digest}&members[0][port]=8101&members[0][mem]=64MiB\
        &members[0][cpu]=0.25&members[0][idle_timeout]=10m&members[0][cold_start_budget]=15s\
        &members[0][health_path]=/healthz&members[0][links]=shop-db\
        &members[1][preset]=postgres\
        &members[1][name]=shop-db&members[1][kind]=service&members[1][health]=tcp&members[1][profile]=generic\
        &members[1][image]=example.com/shop/db:1@{digest}&members[1][port]={db_port}&members[1][mem]=256MiB\
        &members[1][cpu]=0.25&members[1][idle_timeout]=10m&members[1][cold_start_budget]=15s\
        &members[1][health_path]=/healthz&members[1][volume_name_0]=pgdata&members[1][volume_path_0]=/var/lib/postgresql/data"
    )
}

#[test]
fn wizard_creates_a_deployment_in_one_commit() {
    let home = wizard_home("create");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
    );
    assert_eq!(response.status, 303);
    assert_eq!(last_commit(&home), "add deployment shop (2 apps)");
    let location = location_of(&response);
    assert!(location.starts_with("/apps?notice=Deployed%20shop%20with%202%20apps."));
    assert!(location.ends_with("#deploy-shop"), "{location}");
    let raw = std::fs::read_to_string(home.join("apps.yaml")).unwrap();
    let apps = platform_domain::parse(&raw).expect("committed yaml parses");
    assert_eq!(apps.len(), 2);
    assert!(apps.iter().all(|app| app
        .deployment
        .as_ref()
        .is_some_and(|name| name.as_str() == "shop")));
}

fn palette_api() -> std::sync::Arc<platformd::context::Api> {
    let home = std::env::temp_dir().join(format!("platform-palette-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("fixture: palette home");
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("fixture: bootstrap owner");
    auth.accounts
        .register(
            "viewer",
            "viewer-password",
            Role::Viewer,
            platformd::unix_now(),
        )
        .expect("fixture: register viewer");
    let api = std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n",
        )
        .expect("fixture: default config parses"),
        &home,
        Arc::new(AtomicBool::new(false)),
        auth,
    ));
    api.store
        .update(&api.state_path(), |state| {
            for (name, deployment, port) in [
                ("shop-web", "shop", 8101),
                ("shop-db", "shop", 5432),
                ("other-app", "", 8102),
            ] {
                state.workloads.insert(
                    name.to_string(),
                    platformd::runtime::workloads::WorkloadState {
                        kind: platform_domain::Kind::Web,
                        deployment: if deployment.is_empty() {
                            None
                        } else {
                            Some(deployment.to_string())
                        },
                        lifecycle: platformd::runtime::workloads::Lifecycle::Running,
                        port,
                        missing_env_file: None,
                        since: platformd::unix_now(),
                    },
                );
            }
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("fixture: seed palette state");
    api
}

#[test]
fn palette_returns_matching_workloads_for_viewers() {
    let api = palette_api();
    let session = session_of(
        api.auth
            .write()
            .unwrap()
            .login("viewer", "viewer-password", platformd::unix_now())
            .expect("the proof pool is initialized"),
    );
    let mut request = request_with_cookie("GET", "/api/palette", &session);
    request.query.insert("q".into(), "shop".into());
    let response = call(&api, &request);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("shop-web"), "{}", response.body);
    assert!(response.body.contains("shop-db"), "{}", response.body);
    assert!(!response.body.contains("other-app"), "{}", response.body);
    let unfiltered = call(&api, &request_with_cookie("GET", "/api/palette", &session));
    assert!(
        unfiltered.body.contains("\"label\":\"Apps\""),
        "pages come first: {}",
        unfiltered.body
    );
    assert!(
        !unfiltered.body.contains("\"label\":\"Users\""),
        "a viewer sees no owner pages: {}",
        unfiltered.body
    );
    assert!(
        !unfiltered.body.contains("\"label\":\"Audit log\""),
        "a viewer cannot read the audit log: {}",
        unfiltered.body
    );
}

#[test]
fn palette_without_a_query_lists_pages_first() {
    let api = palette_api();
    let (session, _) = session_and_csrf(&api);
    let response = call(&api, &request_with_cookie("GET", "/api/palette", &session));
    assert_eq!(response.status, 200);
    let body = response.body;
    let first_app = body.find("\"app\"").expect("an app row");
    assert!(
        first_app > body.find("New deployment").expect("pages first"),
        "pages are listed before apps: {body}"
    );
    assert!(body.contains("shop-web"));
}

#[test]
fn palette_redirects_anonymous_visitors_to_login() {
    let api = api_with_owner();
    let response = call(&api, &request("GET", "/palette"));
    assert_eq!(response.status, 303);
    let location = response
        .headers
        .iter()
        .find(|(name, _)| name == "Location")
        .map(|(_, value)| value.clone())
        .expect("Location header");
    assert!(location.starts_with("/auth/login"), "{location}");
}

#[test]
fn workload_delete_confirm_serves_the_shell() {
    let api = api_with_home(home_with_apps("delete-confirm"));
    let (session, _) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie("GET", "/apps/shop-web/delete", &session),
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("<div id=\"root\">"));
}

#[test]
fn user_delete_confirm_serves_the_shell() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie("GET", "/admin/users/bob/delete", &session),
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("<div id=\"root\">"));
}

#[test]
fn page_gets_serve_the_shell_with_their_role_gates() {
    let api = api_with_home(home_with_apps("page-gates"));
    let (session, _) = session_and_csrf(&api);
    for path in ["/apps/shop-web/edit", "/apps/shop-web/env", "/admin/users"] {
        let response = call(&api, &request_with_cookie("GET", path, &session));
        assert_eq!((path, response.status), (path, 200), "{path}");
        assert!(response.body.contains("<div id=\"root\">"), "{path}");
    }
}

#[test]
fn image_resolve_passes_pinned_input_through() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let pinned = "redis:7@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/images/resolve",
            &session,
            &format!("csrf={csrf}&image={pinned}"),
        ),
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains(pinned));
}

#[test]
fn image_resolve_rejects_garbage_without_fetching() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let response = call(
        &api,
        &request_with_cookie_and_form(
            "POST",
            "/images/resolve",
            &session,
            &format!("csrf={csrf}&image=not%20an%20image"),
        ),
    );
    assert_eq!(response.status, 422);
    assert!(response.body.contains("not an image reference"));
}

#[test]
fn html_pages_opt_out_of_caching() {
    let api = api_with_owner();
    let response = call(&api, &request("GET", "/auth/login"));
    assert_eq!(response.status, 200);
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Cache-Control" && value == "no-cache"),
        "authenticated pages must revalidate: {:?}",
        response.headers
    );
}

fn api_with_home(home: std::path::PathBuf) -> std::sync::Arc<platformd::context::Api> {
    std::fs::create_dir_all(&home).expect("home");
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n",
        )
        .expect("fixture: default config parses"),
        home,
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

fn unique_home(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("platformd-test-{}-{tag}", std::process::id()))
}

#[test]
fn validate_reports_one_field_error_as_text() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&field=image&image=redis:7");
    let response = call(
        &api,
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
    );
    assert_eq!(response.status, 200);
    assert!(
        !response.body.is_empty(),
        "expected the image error as text"
    );
}

#[test]
fn validate_returns_empty_for_clean_field() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&field=port&port=8100&image=redis:7");
    let response = call(
        &api,
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.is_empty(),
        "clean port must clear: {:?}",
        response.body
    );
}

#[test]
fn validate_rejects_unknown_field() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&field=bogus");
    let response = call(
        &api,
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
    );
    assert_eq!(response.status, 400);
}

#[test]
fn validate_refuses_anonymous_calls() {
    let api = api_with_owner();
    let response = call(
        &api,
        &request_with_form("POST", "/apps/validate", "field=port&port=8100"),
    );
    assert!(
        response.status == 303 || response.status == 401 || response.status == 403,
        "anonymous validate must not succeed: {}",
        response.status
    );
}

#[test]
fn backups_page_serves_the_shell() {
    let api = api_with_home(unique_home("backups-missing"));
    let (session, _) = session_and_csrf(&api);
    let response = call(&api, &request_with_cookie("GET", "/backups", &session));
    assert_eq!(response.status, 200);
    assert!(response.body.contains("<div id=\"root\">"));
}

#[test]
fn backups_api_still_500s_on_corrupt_spec() {
    let home = unique_home("backups-corrupt");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("apps.yaml"), "{{{\n").expect("garbage");
    let api = api_with_home(home);
    let (session, _) = session_and_csrf(&api);
    let response = call(&api, &request_with_cookie("GET", "/api/backups", &session));
    assert_eq!(response.status, 500);
}

fn home_with_apps(tag: &str) -> std::path::PathBuf {
    let home = unique_home(tag);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("fixture: apps home");
    let digest = "ef".repeat(32);
    std::fs::write(
        home.join("apps.yaml"),
        format!(
            "apps:\n\
            \x20 - name: shop-web\n\
            \x20   profile: generic\n\
            \x20   image: example.com/a:1@sha256:{digest}\n\
            \x20   port: 8101\n\
            \x20   mem: 256MiB\n\
            \x20 - name: shop-db\n\
            \x20   kind: service\n\
            \x20   health: tcp\n\
            \x20   profile: generic\n\
            \x20   image: example.com/a:1@sha256:{digest}\n\
            \x20   port: 5432\n\
            \x20   mem: 256MiB\n"
        ),
    )
    .expect("fixture: seed apps.yaml");
    home
}

#[test]
fn the_spa_shell_needs_a_session() {
    let api = api_with_owner();
    let anonymous = call(&api, &request("GET", "/apps"));
    assert_eq!(anonymous.status, 303, "anonymous is sent to sign in");
    assert!(
        location_of(&anonymous).starts_with("/auth/login"),
        "{}",
        location_of(&anonymous)
    );

    let (session, _) = session_and_csrf(&api);
    let signed_in = call(&api, &request_with_cookie("GET", "/apps", &session));
    assert_eq!(signed_in.status, 200, "a session gets the shell");
    assert!(
        signed_in.body.contains("/assets/"),
        "the shell loads its bundle: {}",
        signed_in.body
    );
    let gone = call(&api, &request_with_cookie("GET", "/v2/apps", &session));
    assert_eq!(gone.status, 404, "the alias is gone");
}
