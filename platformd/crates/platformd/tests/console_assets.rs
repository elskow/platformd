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
    assert!(
        response
            .body
            .contains(r#"<meta name="robots" content="noindex,nofollow" />"#),
        "the private console shell must tell crawlers not to index it"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "x-robots-tag" && value == "noindex, nofollow"),
        "HTML and API responses must carry the crawler header"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "x-content-type-options" && value == "nosniff"),
        "responses must opt out of MIME sniffing"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| {
                name == "content-security-policy"
                    && value
                        == "default-src 'self'; \
                            script-src 'self' 'sha256-Q8faKHSBZLwQDiEZOi1cOoZin9CE5fqWIG5CdSzRuFk=' 'sha256-/Ljr4firYijxzqYYu5P8LwFUuaK42TCJs/0V35sempI='; \
                            style-src 'self' 'unsafe-inline'; \
                            img-src 'self' data:; \
                            font-src 'self'; \
                            connect-src 'self'; \
                            object-src 'none'; \
                            base-uri 'self'; \
                            form-action 'self'; \
                            frame-ancestors 'none'"
            }),
        "the console must carry the full CSP and remain unframeable"
    );
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "strict-transport-security"
                && value == "max-age=63072000; includeSubDomains"),
        "the console must carry HSTS"
    );
}

#[test]
fn client_routes_all_serve_the_shell() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    for path in [
        "/apps",
        "/apps/shop-web",
        "/spec",
        "/projects",
        "/projects/new",
        "/projects/prospectus",
        "/deployments/new",
        "/admin/github",
    ] {
        let response = support::call(&api, signed_in(&api, path));
        assert_eq!(response.status, 200, "{path}");
        assert!(response.body.contains("<div id=\"root\">"), "{path}");
    }
}

#[test]
fn unknown_html_routes_return_a_real_404_shell() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    let mut request = signed_in(&api, "/not-a-console-route");
    request.headers.insert("accept".into(), "text/html".into());
    let response = support::call(&api, request);
    assert_eq!(response.status, 404);
    assert!(response.body.contains("<div id=\"root\">"));
    assert!(response
        .headers
        .iter()
        .any(|(name, value)| name == "x-robots-tag" && value == "noindex, nofollow"));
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
fn compressible_assets_are_gzip_encoded_when_accepted() {
    let name = assets::paths()
        .find(|name| {
            assets::get_name(name)
                .is_some_and(|asset| asset.gzip.is_some_and(|gzip| !gzip.is_empty()))
        })
        .expect("a compressible asset");
    let api = api_with_owner(shared_home("platformd-console-test"));
    let mut gzip_request = request("GET", &format!("/assets/{name}"));
    gzip_request
        .headers
        .insert("accept-encoding".into(), "gzip, br".into());
    let response = support::call(&api, gzip_request);
    assert_eq!(response.status, 200);
    assert!(
        response.headers.iter().any(|(header, value)| header
            .eq_ignore_ascii_case("content-encoding")
            && value == "gzip"),
        "accepted gzip assets should be precompressed"
    );
    assert!(
        response.headers.iter().any(|(header, value)| {
            header.eq_ignore_ascii_case("vary")
                && value
                    .split(',')
                    .any(|part| part.trim().eq_ignore_ascii_case("accept-encoding"))
        }),
        "negotiated responses must vary on Accept-Encoding"
    );

    let identity = support::call(&api, request("GET", &format!("/assets/{name}")));
    assert_eq!(identity.status, 200);
    assert!(
        !identity
            .headers
            .iter()
            .any(|(header, _)| header.eq_ignore_ascii_case("content-encoding")),
        "clients without gzip support get the original asset"
    );

    let mut refused = request("GET", &format!("/assets/{name}"));
    refused
        .headers
        .insert("accept-encoding".into(), "gzip;q=0, identity".into());
    let refused = support::call(&api, refused);
    assert!(
        !refused
            .headers
            .iter()
            .any(|(header, _)| header.eq_ignore_ascii_case("content-encoding")),
        "q=0 disables gzip"
    );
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
    assert_eq!(by_name.gzip, by_path.gzip);
    assert_eq!(by_name.content_type, by_path.content_type);
    assert!(assets::get_name("").is_none());
    assert!(assets::get_name("nested/file.js").is_none());
    assert!(assets::get_name("../Cargo.toml").is_none());
}

#[test]
fn auth_pages_are_not_indexed() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    let response = support::call(&api, request("GET", "/auth/login"));
    assert_eq!(response.status, 200);
    assert!(response
        .body
        .contains(r#"<meta name="robots" content="noindex,nofollow" />"#));
    assert!(response
        .headers
        .iter()
        .any(|(name, value)| name == "x-robots-tag" && value == "noindex, nofollow"));
}

#[test]
fn html_shells_reference_the_root_favicon() {
    for (screen, html) in [
        ("index", assets::index()),
        ("auth", assets::auth()),
        ("landing", assets::landing()),
    ] {
        assert!(
            html.contains(r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg" />"#),
            "{screen} must reference /favicon.svg"
        );
        assert!(
            !html.contains("/assets/favicon.svg"),
            "{screen} must not reference /assets/favicon.svg"
        );
    }
}

#[test]
fn robots_and_favicons_are_served() {
    let api = api_with_owner(shared_home("platformd-console-test"));
    let robots = support::call(&api, request("GET", "/robots.txt"));
    assert_eq!(robots.status, 200);
    assert_eq!(robots.content_type, "text/plain; charset=utf-8");
    assert_eq!(robots.body, "User-agent: *\nDisallow: /\n");

    let svg = support::call(&api, request("GET", "/favicon.svg"));
    assert_eq!(svg.status, 200);
    assert_eq!(svg.content_type, "image/svg+xml");
    assert!(svg.body.contains("<svg"));

    let ico = support::call(&api, request("GET", "/favicon.ico"));
    assert_eq!(ico.status, 308);
    assert!(ico
        .headers
        .iter()
        .any(|(name, value)| name == "Location" && value == "/favicon.svg"));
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
