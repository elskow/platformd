//! Contract of the routed owner surface: the dispatcher applies role and CSRF
//! guards, normalizes one trailing slash, answers 405 for a known path with the
//! wrong method, and hands the handler the validated actor.

use platformd::auth::{Accounts, AuthState, LoginOutcome, Role, Sessions};
use platformd::context::Api;
use platformd::handler::route;
use platformd::transport::Request;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const PASSWORD: &str = "correct-horse-battery";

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

fn cookie(mut request: Request, session: &str) -> Request {
    request
        .headers
        .insert("cookie".into(), format!("platformd_session={session}"));
    request
}

fn form(mut request: Request, body: &str) -> Request {
    request.body = body.to_string();
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request
}

struct Fixture {
    api: Api,
    owner: String,
    viewer: String,
    csrf: String,
}

fn fixture(tag: &str) -> Fixture {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let now = platformd::unix_now();
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", PASSWORD, now).expect("owner");
    auth.accounts
        .register("viewer", "viewer-password", Role::Viewer, now)
        .expect("viewer");
    let owner = session(&mut auth, "owner", PASSWORD, now);
    let viewer = session(&mut auth, "viewer", "viewer-password", now);
    let csrf = auth.issue_csrf(&owner, now);

    let home = std::env::temp_dir().join(format!("platformd-routing-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&home).expect("home");
    let config = platformd::runtime::config::Config::parse(
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[dns]\nsuffix = \"helmyl.com\"\n",
    )
    .expect("fixture config parses");
    let api = Api::new(config, home, Arc::new(AtomicBool::new(false)), auth);
    Fixture {
        api,
        owner,
        viewer,
        csrf,
    }
}

fn session(auth: &mut AuthState, user: &str, password: &str, now: u64) -> String {
    match auth
        .login(user, password, now)
        .expect("the proof pool is initialized")
    {
        LoginOutcome::Session(id) => id,
        other => panic!("expected a session, got {other:?}"),
    }
}

#[test]
fn the_table_serves_an_owner_route_and_normalizes_the_trailing_slash() {
    let fixture = fixture("owner");
    for path in ["/admin/users", "/admin/users/"] {
        let response = route(&cookie(request("GET", path), &fixture.owner), &fixture.api);
        assert_eq!(response.status, 200, "{path}: {}", response.body);
    }
}

#[test]
fn the_table_denies_a_lower_role() {
    let fixture = fixture("viewer");
    let response = route(
        &cookie(request("GET", "/admin/users"), &fixture.viewer),
        &fixture.api,
    );
    assert_eq!(response.status, 403);
}

#[test]
fn an_anonymous_page_is_sent_to_sign_in() {
    let fixture = fixture("anonymous");
    let response = route(&request("GET", "/admin/users"), &fixture.api);
    assert_eq!(response.status, 303);
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Location" && value.starts_with("/auth/login")),
        "{:?}",
        response.headers
    );
}

#[test]
fn a_write_route_requires_a_csrf_proof() {
    let fixture = fixture("csrf-missing");
    let write = form(
        cookie(request("POST", "/admin/users/viewer/role"), &fixture.owner),
        "role=operator",
    );
    let response = route(&write, &fixture.api);
    assert_eq!(response.status, 403, "{}", response.body);
}

#[test]
fn a_write_route_reaches_the_handler_with_the_actor_and_csrf() {
    let fixture = fixture("csrf-ok");
    let mut write = form(
        cookie(request("POST", "/admin/users/viewer/role"), &fixture.owner),
        "role=operator",
    );
    write
        .headers
        .insert("x-csrf-token".into(), fixture.csrf.clone());
    let response = route(&write, &fixture.api);
    assert_eq!(response.status, 303, "{}", response.body);
    let role = fixture
        .api
        .auth
        .read()
        .expect("auth")
        .accounts
        .get("viewer")
        .expect("viewer")
        .role;
    assert_eq!(role, Role::Operator);
}

#[test]
fn a_known_path_with_the_wrong_method_is_405() {
    let fixture = fixture("method");
    let read = route(
        &cookie(request("GET", "/admin/users/create"), &fixture.owner),
        &fixture.api,
    );
    assert_eq!(read.status, 405, "{}", read.body);
    let write = route(
        &cookie(request("POST", "/admin/audit"), &fixture.owner),
        &fixture.api,
    );
    assert_eq!(write.status, 405, "{}", write.body);
}

#[test]
fn an_unknown_path_falls_through_to_the_404_shell() {
    let fixture = fixture("unknown");
    let response = route(
        &cookie(request("GET", "/admin/nope"), &fixture.owner),
        &fixture.api,
    );
    assert_eq!(response.status, 404);
}
