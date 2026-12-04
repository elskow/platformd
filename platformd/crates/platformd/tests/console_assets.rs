mod support;

use platformd::assets;
use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::transport::Request;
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

fn signed_in(api: &platformd::context::Api, path: &str) -> Request {
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let id = {
        let mut auth = api.auth.write().expect("auth");
        match auth
            .login("owner", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            platformd::auth::LoginOutcome::Session(id) => id,
            other => panic!("expected a session, got {other:?}"),
        }
    };
    let mut request = request("GET", path);
    request
        .headers
        .insert("cookie".into(), format!("platformd_session={id}"));
    request
}

fn api() -> std::sync::Arc<platformd::context::Api> {
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .expect("bootstrap");
    let home = std::env::temp_dir().join(format!("platformd-console-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&home);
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

#[test]
fn the_shell_is_served_at_the_root() {
    let api = api();
    let response = support::call(&api, &signed_in(&api, "/"));
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type, "text/html; charset=utf-8");
    assert!(
        response.body.contains("<div id=\"root\">"),
        "the SPA mount point is present"
    );
    assert!(
        response.body.contains("/assets/"),
        "the shell points at built assets"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Cache-Control" && value == "no-cache"),
        "the shell must revalidate"
    );
}

#[test]
fn client_routes_all_serve_the_shell() {
    let api = api();
    for path in ["/apps", "/apps/shop-web", "/deployments/new"] {
        let response = support::call(&api, &signed_in(&api, path));
        assert_eq!(response.status, 200, "{path}");
        assert!(response.body.contains("<div id=\"root\">"), "{path}");
    }
}

#[test]
fn the_v2_alias_is_gone() {
    let api = api();
    for path in ["/v2", "/v2/apps"] {
        let response = support::call(&api, &signed_in(&api, path));
        assert_eq!(response.status, 404, "{path}");
    }
}

#[test]
fn built_assets_are_served_and_immutable() {
    let name = assets::paths()
        .find(|name| name.to_ascii_lowercase().ends_with(".js"))
        .expect("the build emits a script");
    let response = support::call(&api(), &request("GET", &format!("/assets/{name}")));
    assert_eq!(response.status, 200);
    assert_eq!(
        response.content_type,
        "application/javascript; charset=utf-8"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "Cache-Control" && value.contains("immutable")),
        "hashed assets are cacheable for a year"
    );
    assert_ne!(response.body, "");
}

#[test]
fn unknown_assets_are_not_the_shell() {
    let response = support::call(&api(), &request("GET", "/assets/does-not-exist.js"));
    assert_eq!(
        response.status, 404,
        "a missing asset must not silently return HTML"
    );
}

#[test]
fn path_traversal_is_refused() {
    assert!(assets::get("/assets/../Cargo.toml").is_none());
    assert!(assets::get("/assets/").is_none());
    assert!(assets::get("/other/index.js").is_none());
}

#[test]
fn the_html_console_still_serves() {
    let response = support::call(&api(), &request("GET", "/"));
    assert!(
        response.is_redirect() || response.content_type.starts_with("text/html"),
        "the old console keeps working during the dual run"
    );
}
