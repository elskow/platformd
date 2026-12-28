mod support;

use platformd::views::assets;
use support::{api_with_owner, request, shared_home, signed_in};

#[test]
fn the_shell_is_served_at_the_root() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    let response = support::call(&api, signed_in(&api, "/"));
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
    let api = api_with_owner(shared_home("platformd-console-test"));
    for path in ["/apps", "/apps/shop-web", "/deployments/new"] {
        let response = support::call(&api, signed_in(&api, path));
        assert_eq!(response.status, 200, "{path}");
        assert!(response.body.contains("<div id=\"root\">"), "{path}");
    }
}

#[test]
fn the_v2_alias_is_gone() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    for path in ["/v2", "/v2/apps"] {
        let response = support::call(&api, signed_in(&api, path));
        assert_eq!(response.status, 404, "{path}");
    }
}

#[test]
fn built_assets_are_served_and_immutable() {
    let name = assets::paths()
        .find(|name| name.to_ascii_lowercase().ends_with(".js"))
        .expect("the build emits a script");
    let response = support::call(
        &api_with_owner(shared_home("platformd-console-test")),
        request("GET", &format!("/assets/{name}")),
    );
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
    let response = support::call(
        &api_with_owner(shared_home("platformd-console-test")),
        request("GET", "/assets/does-not-exist.js"),
    );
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
fn bare_asset_names_look_up_the_same_asset() {
    let name = assets::paths().next().expect("the build emits an asset");
    let by_path = assets::get(&format!("/assets/{name}")).expect("asset by path");
    let by_name = assets::get_name(name).expect("asset by name");
    assert_eq!(by_name.body, by_path.body);
    assert_eq!(by_name.content_type, by_path.content_type);
    assert!(assets::get_name("").is_none());
    assert!(assets::get_name("nested/file.js").is_none());
    assert!(assets::get_name("../Cargo.toml").is_none());
}

#[test]
fn the_html_console_still_serves() {
    let response = support::call(
        &api_with_owner(shared_home("platformd-console-test")),
        request("GET", "/"),
    );
    assert!(
        response.is_redirect() || response.content_type.starts_with("text/html"),
        "the old console keeps working during the dual run"
    );
}
