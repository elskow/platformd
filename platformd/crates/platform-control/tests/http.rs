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

#[test]
fn serves_vendored_htmx_with_immutable_caching() {
    let api = api_with_owner();
    let response = route(&request("GET", platform_control::urls::STATIC_HTMX), &api);
    assert_eq!(response.status, 200);
    assert_eq!(
        response.content_type,
        "application/javascript; charset=utf-8"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Cache-Control"
                && value == "public, max-age=31536000, immutable"),
        "version-pinned assets cache forever: {:?}",
        response.headers
    );
    assert!(
        response.body.len() > 10 * 1024,
        "the htmx bundle is vendored whole"
    );
}

#[test]
fn serves_console_script_without_a_session() {
    let api = api_with_owner();
    let response = route(
        &request("GET", platform_control::urls::STATIC_CONSOLE),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("menu-toggle"));
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Cache-Control" && value == "no-cache"),
        "first-party script must revalidate: {:?}",
        response.headers
    );
}

fn wizard_home(tag: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("platform-wizard-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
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
    std::fs::write(home.join("apps.yaml"), "apps: []\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "first"]);
    home
}

fn wizard_api(home: &std::path::Path) -> platform_control::context::Api {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .expect("bootstrap");
    platform_control::context::Api::new(
        platform_runtime::config::Config::parse("[paths]\nstate = \"state.json\"\n").unwrap(),
        home,
        Arc::new(AtomicBool::new(false)),
        auth,
    )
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
fn wizard_renders_web_plus_picked_services() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("name".into(), "shop".into());
    request
        .query
        .insert("services".into(), "postgres,redis".into());
    request.query.insert("extra".into(), "1".into());
    request.query.insert("step".into(), "2".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    for index in 0..4 {
        assert!(
            response.body.contains(&format!("members[{index}][name]")),
            "member {index} renders"
        );
    }
    assert!(!response.body.contains("members[4][name]"));
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
    assert!(response.body.contains("value=\"shop-cache\""));
    assert!(response.body.contains("value=\"shop-svc-1\""));
    assert!(response
        .body
        .contains("value=\"shop-db, shop-cache, shop-svc-1\""));
    assert!(response.body.contains("PostgreSQL"));
    assert!(response.body.contains("Service 1"));
}

#[test]
fn wizard_creates_a_deployment_in_one_commit() {
    let home = wizard_home("create");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("add deployment shop (2 components)"));
    let raw = std::fs::read_to_string(home.join("apps.yaml")).unwrap();
    let apps = platform_core::parse(&raw).expect("committed yaml parses");
    assert_eq!(apps.len(), 2);
    assert!(apps.iter().all(|app| app
        .deployment
        .as_ref()
        .is_some_and(|name| name.as_str() == "shop")));
}

#[test]
fn wizard_rerenders_indexed_errors_with_input_preserved() {
    let home = wizard_home("dup");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "8101"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("does not suit a service component"));
    assert!(response
        .body
        .contains("aria-describedby=\"member-1-port-error\""));
    assert!(response.body.contains("id=\"member-1-port-error\""));
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
    assert!(!response.body.contains("add deployment shop"));
    let raw = std::fs::read_to_string(home.join("apps.yaml")).unwrap();
    assert_eq!(platform_core::parse(&raw).unwrap().len(), 0);
}

fn palette_api() -> platform_control::context::Api {
    let home = std::env::temp_dir().join(format!("platform-palette-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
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
    let api = platform_control::context::Api::new(
        platform_runtime::config::Config::parse("[paths]\nstate = \"state.json\"\n").unwrap(),
        &home,
        Arc::new(AtomicBool::new(false)),
        auth,
    );
    api.store
        .update(&api.state_path(), |state| {
            for (name, deployment, port) in [
                ("shop-web", "shop", 8101),
                ("shop-db", "shop", 5432),
                ("other-app", "", 8102),
            ] {
                state.workloads.insert(
                    name.to_string(),
                    platform_runtime::workloads::WorkloadState {
                        kind: platform_core::Kind::Web,
                        deployment: if deployment.is_empty() {
                            None
                        } else {
                            Some(deployment.to_string())
                        },
                        lifecycle: platform_runtime::workloads::Lifecycle::Running,
                        port,
                        missing_env_file: None,
                        since: platform_control::unix_now(),
                    },
                );
            }
            Ok::<(), platform_runtime::workloads::StateError>(())
        })
        .unwrap();
    api
}

#[test]
fn palette_returns_matching_workloads_for_viewers() {
    let api = palette_api();
    let session = session_of(api.auth.lock().unwrap().login(
        "viewer",
        "viewer-password",
        platform_control::unix_now(),
    ));
    let mut request = request_with_cookie("GET", "/palette", &session);
    request.query.insert("q".into(), "shop".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("/apps/shop-web/edit"));
    assert!(response.body.contains("/apps/shop-db/edit"));
    assert!(response.body.contains("/#deploy-shop"));
    assert!(!response.body.contains("other-app"));
    let unfiltered = route(&request_with_cookie("GET", "/palette", &session), &api);
    assert!(unfiltered.body.contains("<span>Apps</span>"));
    assert!(!unfiltered.body.contains("Users"));
}

#[test]
fn palette_without_a_query_lists_pages_first() {
    let api = palette_api();
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/palette", &session), &api);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("/deployments/new"));
    assert!(response.body.contains("shop-web"));
    assert!(!response.body.contains("<html"));
}

#[test]
fn palette_redirects_anonymous_visitors_to_login() {
    let api = api_with_owner();
    let response = route(&request("GET", "/palette"), &api);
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
fn workload_delete_asks_first() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie("GET", "/apps/shop-web/delete", &session),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Delete shop-web?"));
    assert!(response.body.contains("action=\"/apps/shop-web/delete\""));
    assert!(response.body.contains("href=\"/apps/shop-web/edit\""));
}

#[test]
fn user_delete_asks_first() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie("GET", "/admin/users/bob/delete", &session),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Delete bob?"));
    assert!(response.body.contains("action=\"/admin/users/bob/delete\""));
    assert!(response.body.contains("href=\"/admin/users\""));
}

#[test]
fn form_controls_are_programmatically_labeled() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let form = route(
        &request_with_cookie("GET", "/apps/shop-web/edit", &session),
        &api,
    );
    assert_eq!(form.status, 200);
    assert!(form.body.contains("for=\"volume-name-0\""));
    assert!(form.body.contains("id=\"volume-name-0\""));
    assert!(form.body.contains("data-url-name"));
    assert!(form.body.contains("data-floor=\"512\""));
    let users = route(&request_with_cookie("GET", "/admin/users", &session), &api);
    assert_eq!(users.status, 200);
    assert!(users.body.contains("aria-label=\"Role for owner\""));
    assert!(users.body.contains("aria-label=\"New password for owner\""));
    assert!(users
        .body
        .contains("title=\"You cannot change your own role.\""));
    let env = route(
        &request_with_cookie("GET", "/apps/shop-web/env", &session),
        &api,
    );
    assert_eq!(env.status, 200);
    assert!(env
        .body
        .contains("aria-label=\"Environment file contents\""));
}

#[test]
fn image_resolve_passes_pinned_input_through() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let pinned = "redis:7@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/images/resolve",
            &session,
            &format!("csrf={csrf}&image={pinned}"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains(pinned));
}

#[test]
fn image_resolve_rejects_garbage_without_fetching() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/images/resolve",
            &session,
            &format!("csrf={csrf}&image=not%20an%20image"),
        ),
        &api,
    );
    assert_eq!(response.status, 422);
    assert!(response.body.contains("not an image reference"));
}

#[test]
fn html_pages_opt_out_of_caching() {
    let api = api_with_owner();
    let response = route(&request("GET", "/auth/login"), &api);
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

fn api_with_home(home: std::path::PathBuf) -> platform_control::context::Api {
    std::fs::create_dir_all(&home).expect("home");
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .expect("bootstrap");
    platform_control::context::Api::new(
        platform_runtime::config::Config::parse("[paths]\nstate = \"state.json\"\n").unwrap(),
        home,
        Arc::new(AtomicBool::new(false)),
        auth,
    )
}

fn unique_home(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("platformd-test-{}-{tag}", std::process::id()))
}

#[test]
fn validate_reports_one_field_error_as_text() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&field=image&image=redis:7");
    let response = route(
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
        &api,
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
    let response = route(
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
        &api,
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
    let response = route(
        &request_with_cookie_and_form("POST", "/apps/validate", &session, &body),
        &api,
    );
    assert_eq!(response.status, 400);
}

#[test]
fn validate_refuses_anonymous_calls() {
    let api = api_with_owner();
    let response = route(
        &request_with_form("POST", "/apps/validate", "field=port&port=8100"),
        &api,
    );
    assert!(
        response.status == 303 || response.status == 401 || response.status == 403,
        "anonymous validate must not succeed: {}",
        response.status
    );
}

#[test]
fn backups_renders_empty_without_repo() {
    let api = api_with_home(unique_home("backups-missing"));
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/backups", &session), &api);
    assert_eq!(response.status, 200);
    assert!(response.body.to_lowercase().contains("backup"));
}

#[test]
fn backups_still_500s_on_corrupt_spec() {
    let home = unique_home("backups-corrupt");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("apps.yaml"), "{{{\n").expect("garbage");
    let api = api_with_home(home);
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/backups", &session), &api);
    assert_eq!(response.status, 500);
}

#[test]
fn wizard_validate_reports_member_field_error() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body =
        format!("csrf={csrf}&deployment=shop&field=members[1][image]&members[1][image]=redis:7");
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/validate", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(!response.body.is_empty(), "expected the member image error");
}

#[test]
fn wizard_validate_clears_clean_member_field() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&field=members[1][port]&members[1][port]=8100&members[1][image]=redis:7"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/validate", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.is_empty(),
        "clean member port must clear: {:?}",
        response.body
    );
}

#[test]
fn wizard_validate_rejects_bad_shapes() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    for field in [
        "members[9][port]",
        "members[x][port]",
        "port",
        "members[1][bogus]",
    ] {
        let body = format!("csrf={csrf}&deployment=shop&field={field}");
        let response = route(
            &request_with_cookie_and_form("POST", "/deployments/validate", &session, &body),
            &api,
        );
        assert_eq!((field, response.status), (field, 400));
    }
}

#[test]
fn wizard_validate_refuses_anonymous_calls() {
    let api = api_with_owner();
    let response = route(
        &request_with_form("POST", "/deployments/validate", "field=members[0][port]"),
        &api,
    );
    assert!(
        response.status == 303 || response.status == 401 || response.status == 403,
        "anonymous wizard validate must not succeed: {}",
        response.status
    );
}

#[test]
fn registries_page_shows_empty_state() {
    let api = api_with_home(unique_home("registries-empty"));
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie("GET", "/admin/registries", &session),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("No private registries yet"));
}

#[test]
fn registries_add_stores_owner_only_without_verify() {
    let home = unique_home("registries-add");
    let api = api_with_home(home.clone());
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&host=reg.example.com&username=deploy&password=s3cret");
    let response = route(
        &request_with_cookie_and_form("POST", "/admin/registries/add", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response
            .body
            .contains("Saved credentials for reg.example.com"),
        "{}",
        response.body
    );
    let path = home.join(".config/containers/auth.json");
    let raw = std::fs::read_to_string(&path).expect("auth.json");
    assert!(raw.contains("reg.example.com"), "{raw}");
    assert!(raw.contains("ZGVwbG95OnMzY3JldA=="), "{raw}");
    assert!(
        !raw.contains("s3cret"),
        "password must not be stored in cleartext"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn registries_add_validates_input() {
    let api = api_with_home(unique_home("registries-bad"));
    let (session, csrf) = session_and_csrf(&api);
    for (host, username, password, want) in [
        ("", "u", "p", "all required"),
        ("not a host", "u", "p", "not a registry host"),
        ("https://x.io", "u", "p", "not a registry host"),
    ] {
        let body = format!("csrf={csrf}&host={host}&username={username}&password={password}");
        let response = route(
            &request_with_cookie_and_form("POST", "/admin/registries/add", &session, &body),
            &api,
        );
        assert_eq!(response.status, 200);
        assert!(response.body.contains(want), "{host}: {}", response.body);
    }
}

#[test]
fn registries_remove_clears_the_entry() {
    let api = api_with_home(unique_home("registries-remove"));
    let (session, csrf) = session_and_csrf(&api);
    let add = format!("csrf={csrf}&host=reg.example.com&username=u&password=p");
    let added = route(
        &request_with_cookie_and_form("POST", "/admin/registries/add", &session, &add),
        &api,
    );
    assert_eq!(added.status, 200);
    let body = format!("csrf={csrf}&host=reg.example.com");
    let removed = route(
        &request_with_cookie_and_form("POST", "/admin/registries/remove", &session, &body),
        &api,
    );
    assert!(
        removed
            .body
            .contains("Removed credentials for reg.example.com"),
        "{}",
        removed.body
    );
    let again = route(
        &request_with_cookie_and_form("POST", "/admin/registries/remove", &session, &body),
        &api,
    );
    assert!(
        again
            .body
            .contains("No credentials stored for reg.example.com"),
        "{}",
        again.body
    );
}

#[test]
fn registries_docker_io_stores_the_api_alias() {
    let home = unique_home("registries-alias");
    let api = api_with_home(home.clone());
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&host=docker.io&username=u&password=p");
    let response = route(
        &request_with_cookie_and_form("POST", "/admin/registries/add", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    let raw =
        std::fs::read_to_string(home.join(".config/containers/auth.json")).expect("auth.json");
    assert!(raw.contains("registry-1.docker.io"), "{raw}");
}

#[test]
fn registries_reject_anonymous_calls() {
    let api = api_with_owner();
    let page = route(&request("GET", "/admin/registries"), &api);
    assert!(
        page.status == 303 || page.status == 401 || page.status == 403,
        "{}",
        page.status
    );
    let add = route(
        &request_with_form(
            "POST",
            "/admin/registries/add",
            "host=x.io&username=u&password=p",
        ),
        &api,
    );
    assert!(
        add.status == 303 || add.status == 401 || add.status == 403,
        "{}",
        add.status
    );
}

#[test]
fn wizard_renders_member_url_previews() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("name".into(), "shop".into());
    request.query.insert("services".into(), "postgres".into());
    request.query.insert("step".into(), "2".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("data-domain"),
        "web member needs a live preview"
    );
    assert!(
        response.body.contains("Live at"),
        "web member shows its URL"
    );
    assert!(
        response
            .body
            .contains("No public URL for service components."),
        "service member says so without JS"
    );
}

#[test]
fn wizard_writes_inline_secrets_with_the_deploy() {
    let home = wizard_home("inline-secrets");
    let api = api_with_home(home.clone());
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "{}&members[1][env_text]=POSTGRES_PASSWORD=hunter2",
        wizard_body(&csrf, "5432")
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/create", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("add deployment shop (2 components)"),
        "{}",
        response.body
    );
    let env = std::fs::read_to_string(home.join(".config/apps/shop-db.env")).expect("env file");
    assert_eq!(env, "POSTGRES_PASSWORD=hunter2");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.join(".config/apps/shop-db.env"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "secrets must be owner-only");
    }
    let raw = std::fs::read_to_string(home.join("apps.yaml")).unwrap();
    let apps = platform_core::parse(&raw).expect("yaml");
    let db = apps
        .iter()
        .find(|app| app.name.as_str() == "shop-db")
        .unwrap();
    assert_eq!(db.env_file.as_deref(), Some("shop-db.env"));
}

#[test]
fn wizard_secrets_prefill_postgres_keys() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("name".into(), "shop".into());
    request.query.insert("services".into(), "postgres".into());
    request.query.insert("step".into(), "2".into());
    let response = route(&request, &api);
    assert!(
        response.body.contains("POSTGRES_PASSWORD="),
        "{}",
        response.body
    );
}

fn api_with_bob(tag: &str) -> platform_control::context::Api {
    let api = api_with_home(unique_home(tag));
    api.auth
        .lock()
        .unwrap()
        .accounts
        .register(
            "bob",
            "bob-password-1",
            Role::Viewer,
            platform_control::unix_now(),
        )
        .unwrap();
    api
}

fn bob_role(api: &platform_control::context::Api) -> Role {
    api.auth.lock().unwrap().accounts.get("bob").unwrap().role
}

fn repo_app_count(api: &platform_control::context::Api) -> usize {
    let home = api.home.clone();
    let repo = platform_runtime::repo::Repo::open(&api.config, &home).expect("repo");
    platform_core::parse(&repo.read().expect("read"))
        .expect("parse")
        .len()
}

#[test]
fn owner_promotes_viewer_to_operator() {
    let api = api_with_bob("role-promote");
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/role",
            &session,
            &format!("csrf={csrf}&role=operator"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("bob is now operator."),
        "{}",
        response.body
    );
    assert_eq!(bob_role(&api), Role::Operator);
}

#[test]
fn owner_cannot_change_own_role() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/owner/role",
            &session,
            &format!("csrf={csrf}&role=viewer"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("You cannot change your own role."),
        "{}",
        response.body
    );
    assert_eq!(
        api.auth.lock().unwrap().accounts.get("owner").unwrap().role,
        Role::Owner
    );
}

#[test]
fn set_role_rejects_unknown_role() {
    let api = api_with_bob("role-bogus");
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/role",
            &session,
            &format!("csrf={csrf}&role=bogus"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(!response.body.contains("is now"), "{}", response.body);
    assert_eq!(bob_role(&api), Role::Viewer);
}

#[test]
fn operator_cannot_change_roles() {
    let api = api_with_bob("role-operator");
    api.auth
        .lock()
        .unwrap()
        .accounts
        .register(
            "odi",
            "odi-password-1",
            Role::Operator,
            platform_control::unix_now(),
        )
        .unwrap();
    let mut guard = api.auth.lock().unwrap();
    let session = session_of(guard.login("odi", "odi-password-1", platform_control::unix_now()));
    let csrf = guard.issue_csrf(&session, platform_control::unix_now());
    drop(guard);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/role",
            &session,
            &format!("csrf={csrf}&role=operator"),
        ),
        &api,
    );
    assert!(
        response.status == 303 || response.status == 403,
        "{}",
        response.status
    );
    assert_eq!(bob_role(&api), Role::Viewer);
}

#[test]
fn set_role_requires_csrf() {
    let api = api_with_bob("role-csrf");
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form("POST", "/admin/users/bob/role", &session, "role=operator"),
        &api,
    );
    assert_eq!(response.status, 403);
    assert_eq!(bob_role(&api), Role::Viewer);
}

#[test]
fn reset_password_revokes_sessions_and_sets_new_secret() {
    let api = api_with_bob("role-reset");
    let mut guard = api.auth.lock().unwrap();
    let bob_session =
        session_of(guard.login("bob", "bob-password-1", platform_control::unix_now()));
    drop(guard);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/password",
            &session,
            &format!("csrf={csrf}&password=new-secret-2"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("sessions were signed out"),
        "{}",
        response.body
    );
    let stale = route(&request_with_cookie("GET", "/api/apps", &bob_session), &api);
    assert_eq!(stale.status, 401);
    let mut guard = api.auth.lock().unwrap();
    assert!(matches!(
        guard.login("bob", "new-secret-2", platform_control::unix_now()),
        LoginOutcome::Session(_)
    ));
}

#[test]
fn owner_deletes_user() {
    let api = api_with_bob("user-delete");
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/delete",
            &session,
            &format!("csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Deleted bob."), "{}", response.body);
    assert!(api.auth.lock().unwrap().accounts.get("bob").is_none());
}

#[test]
fn owner_cannot_delete_self() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/owner/delete",
            &session,
            &format!("csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("You cannot delete yourself."),
        "{}",
        response.body
    );
    assert!(api.auth.lock().unwrap().accounts.get("owner").is_some());
}

#[test]
fn workload_delete_leaves_the_repo_smaller() {
    let home = wizard_home("app-delete");
    let api = api_with_home(home);
    let (session, csrf) = session_and_csrf(&api);
    let created = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
        &api,
    );
    assert_eq!(created.status, 200);
    assert_eq!(repo_app_count(&api), 2);
    let deleted = route(
        &request_with_cookie_and_form(
            "POST",
            "/apps/shop-web/delete",
            &session,
            &format!("csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(deleted.status, 200);
    assert!(
        deleted.body.contains("Deleted shop-web"),
        "{}",
        deleted.body
    );
    assert_eq!(repo_app_count(&api), 1);
    let last = route(
        &request_with_cookie_and_form(
            "POST",
            "/apps/shop-db/delete",
            &session,
            &format!("csrf={csrf}"),
        ),
        &api,
    );
    assert_eq!(last.status, 200);
    assert_eq!(repo_app_count(&api), 1, "the last workload is protected");
}
#[test]
fn login_redirect_rejects_crlf_in_next() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/auth/login", &session);
    request
        .query
        .insert("next".into(), "/\r\nSet-Cookie: evil=x".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 303);
    let location = response
        .headers
        .iter()
        .find(|(name, _)| name == "Location")
        .map(|(_, value)| value.clone())
        .expect("Location header");
    assert_eq!(location, "/");
}

#[test]
fn env_page_rejects_traversal_names() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    for path in [
        "/apps/../../secret/env",
        "/apps//etc/x/env",
        "/apps/%2e%2e/env",
    ] {
        let response = route(&request_with_cookie("GET", path, &session), &api);
        assert_eq!((path, response.status), (path, 400));
    }
}

#[test]
fn password_reset_persists_revoked_sessions_to_disk() {
    let home = unique_home("role-reset-disk");
    let api = api_with_home(home.clone());
    api.auth
        .lock()
        .unwrap()
        .accounts
        .register(
            "bob",
            "bob-password-1",
            Role::Viewer,
            platform_control::unix_now(),
        )
        .unwrap();
    let mut guard = api.auth.lock().unwrap();
    let bob_session =
        session_of(guard.login("bob", "bob-password-1", platform_control::unix_now()));
    drop(guard);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/admin/users/bob/password",
            &session,
            &format!("csrf={csrf}&password=new-secret-2"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    let sessions_path = home.join(".local/state/platformd/sessions.json");
    let raw = std::fs::read_to_string(&sessions_path).expect("sessions persisted");
    assert!(
        !raw.contains(&bob_session),
        "revoked session must not reload after restart"
    );
}

#[test]
fn deployment_start_rejects_evil_names() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    for path in [
        "/deployments/../../x/start",
        "/deployments//stop",
        "/deployments/a%20b/stop",
    ] {
        let response = route(
            &request_with_cookie_and_form("POST", path, &session, &format!("csrf={csrf}")),
            &api,
        );
        assert_eq!((path, response.status), (path, 404));
    }
}

#[test]
fn api_rejects_cross_origin_posts() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut evil = request_with_cookie("POST", "/api/reconcile", &session);
    evil.headers.insert("host".into(), "127.0.0.1:8200".into());
    evil.headers
        .insert("origin".into(), "http://evil.example".into());
    assert_eq!(route(&evil, &api).status, 403);

    let mut legit = request_with_cookie("POST", "/api/reconcile", &session);
    legit.headers.insert("host".into(), "127.0.0.1:8200".into());
    legit
        .headers
        .insert("origin".into(), "http://127.0.0.1:8200".into());
    assert_ne!(route(&legit, &api).status, 403);

    let scripted = request_with_cookie("POST", "/api/reconcile", &session);
    assert_ne!(route(&scripted, &api).status, 403);
}

#[test]
fn lockout_from_one_client_does_not_block_another() {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner(
        "owner",
        "correct-horse-battery",
        platform_control::unix_now(),
    )
    .unwrap();
    let attacker: std::net::IpAddr = "203.0.113.7".parse().unwrap();
    let owner_ip: std::net::IpAddr = "198.51.100.9".parse().unwrap();
    for _ in 0..8 {
        assert!(matches!(
            auth.login_from(
                "owner",
                "wrong",
                platform_control::unix_now(),
                Some(attacker)
            ),
            LoginOutcome::Rejected
        ));
    }
    assert!(matches!(
        auth.login_from(
            "owner",
            "wrong",
            platform_control::unix_now(),
            Some(attacker)
        ),
        LoginOutcome::Locked { .. }
    ));
    assert!(matches!(
        auth.login_from(
            "owner",
            "correct-horse-battery",
            platform_control::unix_now(),
            Some(owner_ip)
        ),
        LoginOutcome::Session(_)
    ));
}

#[test]
fn wizard_create_names_a_missing_repo_file() {
    let api = api_with_home(unique_home("repo-missing-wizard"));
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &format!("csrf={csrf}&deployment=shop"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("is missing"), "{}", response.body);
}

#[test]
fn edit_page_shows_recent_logs_section() {
    let home = wizard_home("edit-logs");
    let api = api_with_home(home);
    let (session, csrf) = session_and_csrf(&api);
    let created = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
        &api,
    );
    assert_eq!(created.status, 200);
    let edit = route(
        &request_with_cookie("GET", "/apps/shop-web/edit", &session),
        &api,
    );
    assert_eq!(edit.status, 200);
    assert!(edit.body.contains("id=\"logs\""), "edit page carries logs");
    assert!(edit.body.contains("No log lines yet"), "quiet units say so");
}

#[test]
fn dashboard_lists_units_missing_from_the_spec() {
    let home = unique_home("dash-unmanaged");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("apps.yaml"), "apps: []\n").unwrap();
    let units = home.join(".config/systemd/user");
    std::fs::create_dir_all(&units).unwrap();
    std::fs::write(units.join("app-ghost.service"), "unit").unwrap();
    let api = api_with_home(home);
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/", &session), &api);
    assert_eq!(response.status, 200);
    assert!(
        response.body.contains("Unmanaged units"),
        "{}",
        response.body
    );
    assert!(response.body.contains("ghost"), "{}", response.body);
}

#[test]
fn dashboard_hides_the_section_when_clean() {
    let home = unique_home("dash-clean");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("apps.yaml"), "apps: []\n").unwrap();
    let api = api_with_home(home);
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/", &session), &api);
    assert_eq!(response.status, 200);
    assert!(!response.body.contains("Unmanaged units"));
}

#[test]
fn unknown_page_renders_branded_404() {
    let api = api_with_owner();
    let response = route(&request("GET", "/nope"), &api);
    assert_eq!(response.status, 404);
    assert!(
        response.content_type.starts_with("text/html"),
        "{}",
        response.content_type
    );
    assert!(
        response.body.contains("Page not found"),
        "{}",
        response.body
    );
    assert!(response.body.contains("/nope"), "{}", response.body);
    assert!(
        !response.body.contains("id=\"palette\""),
        "anonymous page has no palette"
    );
}

#[test]
fn authed_404_keeps_nav_and_search_hint() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/nope", &session), &api);
    assert_eq!(response.status, 404);
    assert!(
        response.body.contains("id=\"palette\""),
        "{}",
        response.body
    );
    assert!(response.body.contains("Ctrl+K"), "{}", response.body);
}

#[test]
fn api_unknown_stays_json() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(&request_with_cookie("GET", "/api/nope", &session), &api);
    assert_eq!(response.status, 404);
    assert!(
        response.content_type.starts_with("application/json"),
        "{}",
        response.content_type
    );
}

#[test]
fn evil_path_echo_escapes() {
    let api = api_with_owner();
    let response = route(&request("GET", "/<script>alert(1)</script>"), &api);
    assert_eq!(response.status, 404);
    assert!(
        response.body.contains("&#60;script&#62;"),
        "{}",
        response.body
    );
    assert!(
        !response.body.contains("<script>alert"),
        "{}",
        response.body
    );
}

#[test]
fn edit_form_shows_current_secrets() {
    let home = wizard_home("edit-secrets");
    let api = api_with_home(home);
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "{}&members[0][env_text]=TOKEN=abc",
        wizard_body(&csrf, "5432")
    );
    route(
        &request_with_cookie_and_form("POST", "/deployments/create", &session, &body),
        &api,
    );
    let edit = route(
        &request_with_cookie("GET", "/apps/shop-web/edit", &session),
        &api,
    );
    assert_eq!(edit.status, 200);
    assert!(edit.body.contains("TOKEN=abc"), "{}", edit.body);
}

#[test]
fn update_rewrites_secrets() {
    let home = wizard_home("update-secrets");
    let api = api_with_home(home.clone());
    let (session, csrf) = session_and_csrf(&api);
    let created = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
        &api,
    );
    assert_eq!(created.status, 200);
    let body = format!(
        "csrf={csrf}&name=shop-web&kind=web&health=http&profile=go&image=example.com/a:1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef&port=8101&mem=64MiB&cpu=0.25&idle_timeout=10m&cold_start_budget=15s&health_path=/healthz&env_text=TOKEN=xyz"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/apps/shop-web/update", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    let env = std::fs::read_to_string(home.join(".config/apps/shop-web.env")).expect("env file");
    assert_eq!(env, "TOKEN=xyz");
}

#[test]
fn wizard_step_one_renders_the_pieces_picker() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie("GET", "/deployments/new", &session),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 1 of 3"));
    assert!(response.body.contains("name=\"name\""));
    assert!(response.body.contains("action=\"/deployments/pieces\""));
    for label in [
        "PostgreSQL",
        "MySQL",
        "MongoDB",
        "Redis",
        "NATS",
        "RabbitMQ",
    ] {
        assert!(response.body.contains(label), "{label} is offered");
    }
    assert!(response.body.contains("value=\"continue\""));
    assert!(!response.body.contains("members[0][name]"));
}

#[test]
fn wizard_continue_rejects_a_blank_name_on_step_one() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&name=&prev_name=&services_postgres=1&op=continue");
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Give the deployment a name."));
    assert!(response.body.contains("Step 1 of 3"));
    assert!(!response.body.contains("members[0][name]"));
}

#[test]
fn wizard_continue_renders_step_two_without_the_picker() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&name=shop&prev_name=&services_postgres=1&op=continue");
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 2 of 3"));
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
    assert!(response.body.contains("value=\"back\""));
    assert!(!response.body.contains("name=\"services_postgres\""));
}

#[test]
fn wizard_back_carries_values_through_step_one() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let back = format!(
        "csrf={csrf}&deployment=shop&op=back\
        &members[0][preset]=&members[0][name]=custom-web&members[0][image]=example/web:1\
        &members[1][preset]=postgres&members[1][name]=shop-db&members[1][env_text]=POSTGRES_PASSWORD%3Dx"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &back),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 1 of 3"));
    assert!(response
        .body
        .contains("services_postgres\" value=\"1\" checked"));
    assert!(response
        .body
        .contains("name=\"members[0][name]\" value=\"custom-web\""));
    let forth = format!(
        "csrf={csrf}&name=shop&prev_name=shop&services_postgres=1&op=continue\
        &members[0][preset]=&members[0][name]=custom-web&members[0][image]=example/web:1\
        &members[1][preset]=postgres&members[1][name]=shop-db&members[1][env_text]=POSTGRES_PASSWORD%3Dx"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &forth),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("value=\"custom-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
}

#[test]
fn wizard_step_two_get_validates_the_name_first() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("step".into(), "2".into());
    request.query.insert("name".into(), "Bad Name".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 1 of 3"));
    assert!(response.body.contains("lowercase letters"));
}

#[test]
fn wizard_create_shows_a_tampered_deployment_name() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("csrf={csrf}&deployment=");
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/create", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("deployment name is required"));
}

#[test]
fn wizard_step_two_renders_a_tab_per_component() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("step".into(), "2".into());
    request.query.insert("name".into(), "shop".into());
    request.query.insert("services".into(), "postgres".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("data-active=\"0\""));
    assert!(response.body.contains("href=\"#member-0\""));
    assert!(response.body.contains("href=\"#member-1\""));
    assert!(response.body.contains("id=\"member-0\" data-panel=\"0\""));
    assert!(response.body.contains("value=\"add-blank\""));
    assert!(!response.body.contains("name=\"remove_blank\""));
}

#[test]
fn wizard_add_blank_keeps_typed_values() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&op=add-blank\
        &members[0][preset]=&members[0][name]=shop-web&members[0][image]=example/web:1\
        &members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("data-active=\"2\""));
    assert!(response.body.contains("value=\"shop-svc-1\""));
    assert!(response.body.contains("value=\"example/web:1\""));
    assert!(response.body.contains("name=\"remove_blank\" value=\"2\""));
}

#[test]
fn wizard_remove_blank_drops_only_that_tab() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&remove_blank=2\
        &members[0][preset]=&members[0][name]=shop-web\
        &members[1][preset]=postgres&members[1][name]=shop-db\
        &members[2][preset]=&members[2][name]=shop-svc-1"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("data-active=\"1\""));
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
    assert!(!response.body.contains("members[2][name]"));
    assert!(!response.body.contains("shop-svc-1"));
}

#[test]
fn wizard_add_blank_stops_at_four() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let mut body = format!(
        "csrf={csrf}&deployment=shop&op=add-blank&members[0][preset]=&members[0][name]=shop-web"
    );
    for index in 1..=4 {
        body.push_str(&format!(
            "&members[{index}][preset]=&members[{index}][name]=shop-svc-{index}"
        ));
    }
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("members[4][name]"));
    assert!(!response.body.contains("members[5][name]"));
    assert!(!response.body.contains("value=\"add-blank\""));
}

#[test]
fn wizard_failed_deploy_activates_the_failing_tab() {
    let home = wizard_home("failing-tab");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/create",
            &session,
            &wizard_body(&csrf, "abc"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("data-active=\"1\""));
    assert!(response.body.contains("has-errors"));
}

#[test]
fn wizard_step_two_posts_to_review() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("step".into(), "2".into());
    request.query.insert("name".into(), "shop".into());
    request.query.insert("services".into(), "postgres".into());
    let response = route(&request, &api);
    assert_eq!(response.status, 200);
    assert!(response.body.contains("action=\"/deployments/review\""));
    assert!(response.body.contains("Review →"));
    assert!(!response.body.contains("Deploy 2 components"));
    assert!(response.body.contains("Creates 2 components at once."));
}

#[test]
fn wizard_review_summarizes_validated_components() {
    let home = wizard_home("review");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/review",
            &session,
            &wizard_body(&csrf, "5432"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 3 of 3"));
    assert!(response.body.contains("shop-web"));
    assert!(response.body.contains("shop-db"));
    assert!(response.body.contains("live at shop-web."));
    assert!(response.body.contains("Deploy 2 components"));
    assert!(response.body.contains("value=\"configure\""));
    assert!(response.body.contains("name=\"members[0][image]\""));
    assert!(response.body.contains("deploys unconfigured"));
}

#[test]
fn wizard_review_marks_configured_secrets() {
    let home = wizard_home("review-secrets");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "{}&members[0][env_text]=FOO%3Dbar",
        wizard_body(&csrf, "5432")
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/review", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("secrets set"));
    assert!(response.body.contains("deploys unconfigured"));
}

#[test]
fn wizard_review_rejects_invalid_input_on_step_two() {
    let home = wizard_home("review-invalid");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let response = route(
        &request_with_cookie_and_form(
            "POST",
            "/deployments/review",
            &session,
            &wizard_body(&csrf, "abc"),
        ),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 2 of 3"));
    assert!(response.body.contains("data-active=\"1\""));
    assert!(!response.body.contains("Step 3 of 3"));
}

#[test]
fn wizard_configure_returns_values_to_step_two() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&op=configure\
        &members[0][preset]=&members[0][name]=shop-web&members[0][image]=example/web:1\
        &members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 2 of 3"));
    assert!(response.body.contains("data-active=\"0\""));
    assert!(response.body.contains("value=\"example/web:1\""));
    assert!(response.body.contains("value=\"shop-db\""));
}

#[test]
fn wizard_review_skips_blank_rows_in_summary() {
    let home = wizard_home("review-blank");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let body = format!("{}&members[2][preset]=", wizard_body(&csrf, "5432"));
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/review", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Deploy 2 components"));
    assert!(response.body.contains("name=\"members[2][preset]\""));
}

#[test]
fn wizard_service_glyphs_resolve() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let step1 = route(
        &request_with_cookie("GET", "/deployments/new", &session),
        &api,
    );
    assert!(step1.body.contains("<use href=\"#i-postgres\"/>"));
    assert!(step1.body.contains("id=\"i-rabbitmq\""));
    assert!(step1.body.contains("id=\"i-globe\""));
    let mut request = request_with_cookie("GET", "/deployments/new", &session);
    request.query.insert("step".into(), "2".into());
    request.query.insert("name".into(), "shop".into());
    let step2 = route(&request, &api);
    assert!(step2.body.contains("<use href=\"#i-globe\"/>"));
}

#[test]
fn audit_failures_render_in_failure_tone() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    {
        let mut guard = api.auth.lock().unwrap();
        guard
            .audit
            .record("helmyl", "failed sign-in", None, None, 1);
    }
    let page = route(&request_with_cookie("GET", "/admin/audit", &session), &api);
    assert_eq!(page.status, 200);
    assert!(page.body.contains("class=\"action failed\""));
    assert!(page.body.contains("failed sign-in"));
}

#[test]
fn wizard_remove_web_leaves_a_solo_deployment() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&remove_web=0\
        &members[0][preset]=&members[0][name]=shop-web\
        &members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(!response.body.contains("shop-web"));
    assert!(response.body.contains("value=\"shop-db\""));
    assert!(response.body.contains("name=\"no_web\" value=\"1\""));
    assert!(response.body.contains("data-active=\"1\""));
}

#[test]
fn wizard_remove_web_refuses_the_last_tab() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&remove_web=0&members[0][preset]=&members[0][name]=shop-web"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("name=\"no_web\" value=\"0\""));
}

#[test]
fn wizard_remove_preset_tab_is_ignored() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let body = format!(
        "csrf={csrf}&deployment=shop&remove_blank=1\
        &members[0][preset]=&members[0][name]=shop-web\
        &members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("value=\"shop-web\""));
    assert!(response.body.contains("value=\"shop-db\""));
}

#[test]
fn wizard_back_resets_a_removed_web_tab() {
    let api = api_with_owner();
    let (session, csrf) = session_and_csrf(&api);
    let back = format!(
        "csrf={csrf}&deployment=shop&op=back&members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let step1 = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &back),
        &api,
    );
    assert_eq!(step1.status, 200);
    assert!(step1.body.contains("Step 1 of 3"));
    let forth = format!(
        "csrf={csrf}&name=shop&prev_name=shop&services_postgres=1&op=continue\
        &members[1][preset]=postgres&members[1][name]=shop-db"
    );
    let step2 = route(
        &request_with_cookie_and_form("POST", "/deployments/pieces", &session, &forth),
        &api,
    );
    assert_eq!(step2.status, 200);
    assert!(step2.body.contains("value=\"shop-web\""));
    assert!(step2.body.contains("value=\"shop-db\""));
}

#[test]
fn wizard_review_commits_a_solo_service() {
    let home = wizard_home("solo-review");
    let api = wizard_api(&home);
    let (session, csrf) = session_and_csrf(&api);
    let digest = "sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
    let body = format!(
        "csrf={csrf}&deployment=cache\
        &members[0][preset]=postgres&members[0][name]=cache-db&members[0][kind]=service&members[0][health]=tcp&members[0][profile]=generic\
        &members[0][image]=example.com/shop/db:1@{digest}&members[0][port]=5432&members[0][mem]=256MiB\
        &members[0][cpu]=0.25&members[0][idle_timeout]=10m&members[0][cold_start_budget]=15s&members[0][health_path]=/healthz"
    );
    let response = route(
        &request_with_cookie_and_form("POST", "/deployments/review", &session, &body),
        &api,
    );
    assert_eq!(response.status, 200);
    assert!(response.body.contains("Step 3 of 3"));
    assert!(response.body.contains("Deploy 1 component"));
    assert!(response.body.contains("cache-db"));
}

#[test]
fn layout_renders_theme_toggle() {
    let api = api_with_owner();
    let (session, _) = session_and_csrf(&api);
    let page = route(&request_with_cookie("GET", "/", &session), &api);
    assert!(page.body.contains("data-theme-toggle"));
    assert!(page.body.contains("localStorage.getItem(\"theme\")"));
    assert!(page.body.contains("id=\"i-sun\""));
    assert!(page.body.contains("id=\"i-moon\""));
}

#[test]
fn apps_list_groups_by_deployment() {
    let home = unique_home("apps-groups");
    std::fs::create_dir_all(&home).unwrap();
    let api = api_with_home(home.clone());
    let (session, _) = session_and_csrf(&api);
    let digest = "ab".repeat(32);
    let yaml = format!(
        "apps:\n\
        \x20 - name: shop-web\n\
        \x20   profile: generic\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 8101\n\
        \x20   deployment: shop\n\
        \x20   mem: 256MiB\n\
        \x20 - name: cache-db\n\
        \x20   kind: service\n\
        \x20   health: tcp\n\
        \x20   profile: generic\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 5432\n\
        \x20   deployment: cache\n\
        \x20   mem: 256MiB\n\
        \x20 - name: lone\n\
        \x20   profile: generic\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 8102\n\
        \x20   mem: 256MiB\n"
    );
    std::fs::write(home.join("apps.yaml"), yaml).unwrap();
    let page = route(&request_with_cookie("GET", "/apps", &session), &api);
    assert_eq!(page.status, 200);
    let body = &page.body;
    let cache = body.find("cache</span>").expect("cache group");
    let cache_db = body.find("cache-db").expect("cache member");
    let shop = body.find(">shop</span>").expect("shop group");
    let shop_web = body.find("shop-web").expect("shop member");
    let ungrouped = body.find("Ungrouped").expect("ungrouped group");
    let lone = body.find(">lone<").expect("lone member");
    assert!(cache < cache_db && cache_db < shop, "alpha order");
    assert!(
        shop < shop_web && shop_web < ungrouped,
        "members follow headers"
    );
    assert!(ungrouped < lone, "ungrouped trails");
    assert!(body.contains("1 component<"), "singular count");
}
