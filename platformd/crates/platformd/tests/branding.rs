mod support;

use platformd::context::Api;
use platformd::runtime::branding::{
    resolve_allowed_path, validate_branding, validate_branding_paths, BrandingConfig, RootMode,
};
use platformd::runtime::config::{Config, IngressMode, TlsMode};
use platformd::runtime::settings::{patch_toml, RuntimeSettings};
use platformd::transport::Response;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[test]
fn default_config_preserves_tunnel_ingress_and_platformd_branding() {
    let cfg = Config::parse("").expect("empty config parses");
    assert_eq!(cfg.ingress.mode, IngressMode::Tunnel);
    assert_eq!(cfg.ingress.tls_mode, TlsMode::Certbot);
    assert_eq!(cfg.branding.name, "platformd");
    assert_eq!(cfg.branding.root_mode, RootMode::Landing);
    assert!(cfg.branding.show_powered_by);
}

#[test]
fn config_parses_public_ingress_and_branding_sections() {
    let raw = r##"
[ingress]
mode = "public"
tls_mode = "wildcard"
console_host = "console.example.com"
acme_email = "ops@example.com"

[branding]
name = "Acme Cloud"
root_mode = "login"
accent_color = "#2563EB"
support_url = "https://acme.example.com/support"
footer_text = "Acme Internal"
show_powered_by = false
"##;
    let cfg = Config::parse(raw).expect("valid config");
    assert_eq!(cfg.ingress.mode, IngressMode::Public);
    assert_eq!(cfg.ingress.tls_mode, TlsMode::Wildcard);
    assert_eq!(
        cfg.ingress.console_host.as_deref(),
        Some("console.example.com")
    );
    assert_eq!(cfg.branding.name, "Acme Cloud");
    assert_eq!(cfg.branding.root_mode, RootMode::Login);
    assert_eq!(cfg.branding.accent_color.as_deref(), Some("#2563eb"));
    assert!(!cfg.branding.show_powered_by);
}

#[test]
fn branding_validation_rejects_bad_hex_and_empty_custom_root() {
    let mut bad_hex = BrandingConfig {
        accent_color: Some("red".into()),
        ..BrandingConfig::default()
    };
    let mut errors = BTreeMap::new();
    validate_branding(&mut bad_hex, &mut errors);
    assert!(errors.contains_key("branding.accent_color"));

    let mut bad_custom = BrandingConfig {
        root_mode: RootMode::Custom,
        ..BrandingConfig::default()
    };
    let mut errors = BTreeMap::new();
    validate_branding(&mut bad_custom, &mut errors);
    assert!(errors.contains_key("branding.root_mode"));

    let mut ok_custom = BrandingConfig {
        root_mode: RootMode::Custom,
        custom_landing_path: Some(PathBuf::from("custom/landing.html")),
        ..BrandingConfig::default()
    };
    let mut errors = BTreeMap::new();
    validate_branding(&mut ok_custom, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn patch_toml_persists_branding_and_preserves_comments() {
    let initial = "# operator comment\n[dns]\nsuffix = \"example.com\"\n";
    let cfg = Config::parse(initial).expect("parse initial");
    let mut settings = RuntimeSettings::from_config(&cfg);
    settings.branding.name = "My PaaS".into();
    settings.branding.root_mode = RootMode::Login;
    settings.branding.accent_color = Some("#0ea5e9".into());
    settings.branding.show_powered_by = false;

    let (rendered, reparsed) = patch_toml(initial, &settings).expect("patch");
    assert!(rendered.contains("# operator comment"));
    assert_eq!(reparsed.branding.name, "My PaaS");
    assert_eq!(reparsed.branding.root_mode, RootMode::Login);
    assert_eq!(reparsed.branding.accent_color.as_deref(), Some("#0ea5e9"));
    assert!(!reparsed.branding.show_powered_by);
}

fn header<'a>(response: &'a Response, name: &str) -> Option<&'a str> {
    response
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn api_with_config(home: &Path, config_path: &Path, raw: &str) -> Arc<Api> {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    if !config_path.exists() {
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent).expect("config parent");
        }
        std::fs::write(config_path, raw).expect("write config");
    }
    let config = Config::parse(raw).expect("config parses");
    Arc::new(Api::new_with_config_path(
        config,
        config_path.to_path_buf(),
        home.to_path_buf(),
        Arc::new(AtomicBool::new(false)),
        support::owner(),
    ))
}

fn upload_request(
    kind: &str,
    content_type: &str,
    body: &str,
    session: &str,
    csrf: &str,
) -> platformd::transport::Request {
    let mut request = support::with_cookie(
        support::with_csrf_header(
            support::request("PUT", &format!("/api/settings/branding/{kind}")),
            csrf,
        ),
        session,
    );
    request
        .headers
        .insert("content-type".into(), content_type.into());
    request.body = body.to_string();
    request
}

const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#111"/></svg>"##;
const FAVICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7"/></svg>"#;

#[test]
fn branding_asset_paths_are_contained_to_branding_and_custom_dirs() {
    let home = support::home("platformd-branding-path", Some("containment"));
    std::fs::create_dir_all(home.join("custom")).expect("custom dir");
    std::fs::write(home.join("custom/landing.html"), "<p>ok</p>").expect("landing");
    std::fs::write(home.join("outside.txt"), "secret").expect("outside");
    let valid = resolve_allowed_path(&home, Path::new("custom/landing.html"));
    assert_eq!(
        valid,
        Some(std::fs::canonicalize(home.join("custom/landing.html")).unwrap())
    );
    assert!(resolve_allowed_path(&home, Path::new("custom/../outside.txt")).is_none());
    assert!(resolve_allowed_path(&home, &home.join("outside.txt")).is_none());
    assert!(resolve_allowed_path(&home, Path::new("/etc/passwd")).is_none());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(home.join("outside.txt"), home.join("custom/escape.html"))
            .expect("symlink");
        assert!(resolve_allowed_path(&home, Path::new("custom/escape.html")).is_none());
    }
    let mut branding = BrandingConfig {
        root_mode: RootMode::Custom,
        custom_landing_path: Some(PathBuf::from("custom/../outside.txt")),
        custom_css_path: Some(PathBuf::from("custom/missing.css")),
        error_pages_dir: Some(PathBuf::from("custom/missing-pages")),
        logo_path: Some(PathBuf::from("outside.txt")),
        favicon_path: Some(PathBuf::from("/etc/passwd")),
        ..BrandingConfig::default()
    };
    let errors = validate_branding_paths(&home, &mut branding);
    for key in [
        "branding.custom_landing_path",
        "branding.custom_css_path",
        "branding.error_pages_dir",
        "branding.logo_path",
        "branding.favicon_path",
    ] {
        assert!(errors.contains_key(key), "missing {key}: {errors:?}");
    }
    let mut ok = BrandingConfig {
        root_mode: RootMode::Custom,
        custom_landing_path: Some(PathBuf::from("custom/landing.html")),
        ..BrandingConfig::default()
    };
    assert!(validate_branding_paths(&home, &mut ok).is_empty());
}

#[test]
fn settings_rejects_escaping_branding_paths_with_field_errors() {
    let home = support::home("platformd-branding-settings", Some("paths"));
    std::fs::create_dir_all(home.join("custom")).expect("custom dir");
    std::fs::write(home.join("custom/landing.html"), "<p>custom</p>").expect("landing");
    std::fs::write(home.join("outside.txt"), "secret").expect("outside");
    let api = support::api_with_owner(home);
    let (session, csrf) = support::login(&api);
    let fetched = support::call(&api, support::signed_in(&api, "/api/settings"));
    let mut body: serde_json::Value = serde_json::from_str(&fetched.body).expect("settings json");
    body["settings"]["branding"]["root_mode"] = serde_json::json!("custom");
    body["settings"]["branding"]["custom_landing_path"] =
        serde_json::json!("custom/../outside.txt");
    let bad = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &body["settings"].to_string(),
            &session,
            &csrf,
        ),
    );
    assert_eq!(bad.status, 400, "{}", bad.body);
    let failure: serde_json::Value = serde_json::from_str(&bad.body).expect("error json");
    assert!(
        failure["fields"]["branding.custom_landing_path"].is_string(),
        "{}",
        bad.body
    );
    body["settings"]["branding"]["custom_landing_path"] = serde_json::json!("custom/landing.html");
    let ok = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &body["settings"].to_string(),
            &session,
            &csrf,
        ),
    );
    assert_eq!(ok.status, 200, "{}", ok.body);
    let root = support::call(&api, support::request("GET", "/"));
    assert_eq!(root.status, 200, "{}", root.body);
    assert_eq!(root.content_type, "text/html; charset=utf-8");
    assert!(root.body.contains("<p>custom</p>"));
    assert!(header(&root, "etag").is_some());
    assert!(header(&root, "last-modified").is_some());
    let mut conditional = support::request("GET", "/");
    conditional.headers.insert(
        "if-none-match".into(),
        header(&root, "etag").unwrap().into(),
    );
    let cached = support::call(&api, conditional);
    assert_eq!(cached.status, 304);
    assert!(cached.body.is_empty());
}

#[test]
fn uploaded_logo_and_favicon_serve_svg_csp_and_conditional_requests() {
    let home = support::home("platformd-branding-upload", Some("serve"));
    let api = support::api_with_owner(home);
    let (session, csrf) = support::login(&api);
    let logo = support::call(
        &api,
        upload_request("logo", "image/svg+xml", LOGO_SVG, &session, &csrf),
    );
    assert_eq!(logo.status, 200, "{}", logo.body);
    let favicon = support::call(
        &api,
        upload_request("favicon", "image/svg+xml", FAVICON_SVG, &session, &csrf),
    );
    assert_eq!(favicon.status, 200, "{}", favicon.body);

    let got_logo = support::call(&api, support::request("GET", "/api/branding/logo"));
    assert_eq!(got_logo.status, 200);
    assert_eq!(got_logo.content_type, "image/svg+xml");
    assert_eq!(got_logo.body, LOGO_SVG);
    assert_eq!(
        header(&got_logo, "content-security-policy"),
        Some("default-src 'none'; style-src 'unsafe-inline'")
    );
    assert_eq!(header(&got_logo, "cache-control"), Some("no-cache"));
    let etag = header(&got_logo, "etag").expect("etag").to_string();
    assert!(header(&got_logo, "last-modified").is_some());

    let mut conditional = support::request("GET", "/api/branding/logo");
    conditional
        .headers
        .insert("if-none-match".into(), etag.clone());
    let cached = support::call(&api, conditional);
    assert_eq!(cached.status, 304);
    assert!(cached.body.is_empty());
    assert_eq!(header(&cached, "etag"), Some(etag.as_str()));
    assert_eq!(
        header(&cached, "content-security-policy"),
        Some("default-src 'none'; style-src 'unsafe-inline'")
    );

    for path in ["/favicon.svg", "/favicon.ico"] {
        let got = support::call(&api, support::request("GET", path));
        assert_eq!(got.status, 200, "{path}");
        assert_eq!(got.body, FAVICON_SVG, "{path}");
        assert_eq!(
            header(&got, "content-security-policy"),
            Some("default-src 'none'; style-src 'unsafe-inline'"),
            "{path}"
        );
        assert!(header(&got, "etag").is_some(), "{path}");
    }
}

#[test]
fn branding_cache_reuses_bytes_until_file_stamp_changes() {
    let home = support::home("platformd-branding-cache", Some("logo"));
    let api = support::api_with_owner(home.clone());
    let (session, csrf) = support::login(&api);
    let first = support::call(
        &api,
        upload_request("logo", "image/svg+xml", LOGO_SVG, &session, &csrf),
    );
    assert_eq!(first.status, 200, "{}", first.body);
    let logo_path = home.join(".local/state/platformd/branding/logo.svg");
    let original_meta = std::fs::metadata(&logo_path).expect("metadata");
    let original_mtime = original_meta.modified().expect("mtime");

    let got = support::call(&api, support::request("GET", "/api/branding/logo"));
    assert_eq!(got.body, LOGO_SVG);
    let etag = header(&got, "etag").expect("etag").to_string();

    let replacement_same_len = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#222"/></svg>"##;
    assert_eq!(replacement_same_len.len(), LOGO_SVG.len());
    {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&logo_path)
            .expect("open logo");
        file.write_all(replacement_same_len.as_bytes())
            .expect("write replacement");
        file.set_modified(original_mtime).expect("restore mtime");
    }
    let cached = support::call(&api, support::request("GET", "/api/branding/logo"));
    assert_eq!(
        cached.body, LOGO_SVG,
        "unchanged stamp must hit cached bytes"
    );
    assert_eq!(header(&cached, "etag"), Some(etag.as_str()));

    let replacement_longer = format!("{replacement_same_len}\n");
    std::fs::write(&logo_path, replacement_longer.as_bytes()).expect("write longer");
    let refreshed = support::call(&api, support::request("GET", "/api/branding/logo"));
    assert_eq!(refreshed.body, replacement_longer);
    assert_ne!(header(&refreshed, "etag"), Some(etag.as_str()));

    std::fs::create_dir_all(home.join("custom")).expect("custom dir");
    std::fs::write(home.join("custom/theme.css"), "body { color: red; }").expect("css");
    let fetched = support::call(&api, support::signed_in(&api, "/api/settings"));
    let mut settings: serde_json::Value =
        serde_json::from_str(&fetched.body).expect("settings json");
    settings["settings"]["branding"]["custom_css_path"] = serde_json::json!("custom/theme.css");
    let saved = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &settings["settings"].to_string(),
            &session,
            &csrf,
        ),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    let css = support::call(&api, support::request("GET", "/api/branding/custom.css"));
    assert_eq!(css.status, 200);
    assert_eq!(css.content_type, "text/css; charset=utf-8");
    assert_eq!(css.body, "body { color: red; }");
    let css_etag = header(&css, "etag").expect("css etag").to_string();
    let mut conditional = support::request("GET", "/api/branding/custom.css");
    conditional.headers.insert("if-none-match".into(), css_etag);
    assert_eq!(support::call(&api, conditional).status, 304);
}

#[test]
fn upload_is_atomic_and_preserves_branding_on_failure() {
    let home = support::home("platformd-branding-atomic", Some("readonly"));
    let old_svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><text>old</text></svg>"#;
    let branding_dir = home.join(".local/state/platformd/branding");
    std::fs::create_dir_all(&branding_dir).expect("branding dir");
    std::fs::write(branding_dir.join("logo.svg"), old_svg).expect("old logo");
    let config_path = home.join("config.toml");
    let raw =
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[branding]\nlogo_path = \".local/state/platformd/branding/logo.svg\"\n";
    let api = api_with_config(&home, &config_path, raw);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&config_path, std::fs::Permissions::from_mode(0o444))
            .expect("readonly config");
    }
    let (session, csrf) = support::login(&api);
    let upload = support::call(
        &api,
        upload_request("logo", "image/svg+xml", LOGO_SVG, &session, &csrf),
    );
    assert_eq!(upload.status, 409, "{}", upload.body);
    let got = support::call(&api, support::request("GET", "/api/branding/logo"));
    assert_eq!(got.body, old_svg);
    assert_eq!(header(&got, "cache-control"), Some("no-cache"));
    assert_eq!(
        header(&got, "content-security-policy"),
        Some("default-src 'none'; style-src 'unsafe-inline'")
    );
    let leftovers: Vec<String> = std::fs::read_dir(&branding_dir)
        .expect("branding dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftovers, vec!["logo.svg"]);

    let invalid = support::call(
        &api,
        upload_request("logo", "text/plain", LOGO_SVG, &session, &csrf),
    );
    assert_eq!(invalid.status, 400, "{}", invalid.body);
    assert_eq!(
        support::call(&api, support::request("GET", "/api/branding/logo")).body,
        old_svg
    );

    let mut delete = support::with_cookie(
        support::with_csrf_header(
            support::request("DELETE", "/api/settings/branding/logo"),
            &csrf,
        ),
        &session,
    );
    delete
        .headers
        .insert("content-type".into(), "application/json".into());
    let removed = support::call(&api, delete);
    assert_eq!(removed.status, 409, "{}", removed.body);
    assert_eq!(
        api.config().branding.logo_path.as_deref(),
        Some(Path::new(".local/state/platformd/branding/logo.svg"))
    );
    assert!(branding_dir.join("logo.svg").exists());
}

#[test]
fn concurrent_uploads_leave_config_and_file_consistent() {
    let home = support::home("platformd-branding-atomic", Some("concurrent"));
    let api = support::api_with_owner(home.clone());
    let (session, csrf) = support::login(&api);
    let first = format!("{LOGO_SVG}<!-- one -->");
    let second = format!("{LOGO_SVG}<!-- two -->");
    let handles: Vec<_> = [first.clone(), second.clone()]
        .into_iter()
        .map(|body| {
            let api = Arc::clone(&api);
            let session = session.clone();
            let csrf = csrf.clone();
            std::thread::spawn(move || {
                let request = upload_request("logo", "image/svg+xml", &body, &session, &csrf);
                support::call(&api, request)
            })
        })
        .collect();
    let mut bodies = Vec::new();
    for handle in handles {
        let response = handle.join().expect("upload thread");
        assert_eq!(response.status, 200, "{}", response.body);
        let json: serde_json::Value = serde_json::from_str(&response.body).expect("json");
        bodies.push(json["path"].as_str().expect("path").to_string());
    }
    let stored = home.join(".local/state/platformd/branding/logo.svg");
    let on_disk = std::fs::read_to_string(&stored).expect("stored logo");
    let served = support::call(&api, support::request("GET", "/api/branding/logo")).body;
    assert_eq!(served, on_disk);
    assert!(on_disk == first || on_disk == second);
    assert_eq!(
        api.config().branding.logo_path.as_deref(),
        Some(Path::new(".local/state/platformd/branding/logo.svg"))
    );
    let leftovers: Vec<String> = std::fs::read_dir(home.join(".local/state/platformd/branding"))
        .expect("branding dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "pages.json")
        .collect();
    assert_eq!(leftovers, vec!["logo.svg"]);
    assert_eq!(bodies.len(), 2);
}

#[test]
fn nginx_branding_pages_file_contains_published_fields() {
    let home = support::home("platformd-branding-pages", Some("write"));
    std::fs::create_dir_all(home.join("custom/pages")).expect("pages dir");
    let raw = r#"
manage_systemd = false
[branding]
name = "Acme Cloud"
support_url = "https://acme.example/support"
error_pages_dir = "custom/pages"
[api]
public_url = "https://console.example"
"#;
    let config = Config::parse(raw).expect("config");
    platformd::runtime::branding::write_nginx_branding_file(&home, &config).expect("publish pages");
    let path = platformd::runtime::branding::nginx_branding_file(&home);
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("pages.json")).expect("json");
    assert_eq!(value["name"], "Acme Cloud");
    assert_eq!(value["console_url"], "https://console.example");
    assert_eq!(value["support_url"], "https://acme.example/support");
    assert_eq!(
        value["error_pages_dir"],
        serde_json::json!(std::fs::canonicalize(home.join("custom/pages")).unwrap())
    );

    let mut settings = RuntimeSettings::from_config(&config);
    settings.branding.error_pages_dir = Some(PathBuf::from("custom/../outside"));
    let (_, parsed) = patch_toml("", &settings).expect("patch");
    assert!(platformd::runtime::branding::write_nginx_branding_file(&home, &parsed).is_err());
}
