mod support;

use platform_domain::{Name, Port, Route};
use platform_nginx::nginx::{self, Layout, Publication};
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn route(name: &str, port: u16) -> Route {
    Route {
        name: Name::new(name).expect("fixture: valid app name"),
        host: platform_domain::Host::new(format!("{name}.example.test"))
            .expect("fixture: valid host"),
        port: Port::new(port).expect("fixture: valid port"),
    }
}

fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("platform-nginx-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("fixture: nginx temp root");
    root
}

fn default_root() -> &'static std::path::Path {
    std::path::Path::new(nginx::bootstrap::WAKING_ROOT)
}

#[test]
fn renders_one_server_block_per_route() {
    let config = nginx::render(
        &[route("go-hello", 8101), route("py-worker", 8102)],
        default_root(),
    );
    assert_eq!(config.matches("server {").count(), 2);
    assert!(config.contains("server_name go-hello.example.test;"));
    assert!(config.contains("upstream app_py_worker {"));
    assert!(config.contains("server 127.0.0.1:8102;"));
    assert!(config.contains("keepalive 16;"));
    assert!(config.contains("proxy_pass http://app_py_worker;"));
    assert!(config.contains("''      '';"));
}

#[test]
fn server_block_maps_upstream_failures_to_a_retryable_503() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("error_page 502 504 =503 /_waking.html;"));
    assert!(config.contains("add_header Retry-After 2 always;"));
    assert!(config.contains("location = /_waking.html"));
    assert!(config.contains("internal;"));
}

#[test]
fn empty_route_table_renders_no_servers() {
    let config = nginx::render(&[], default_root());
    assert!(!config.contains("server {"));
    assert!(config.contains("do not edit"));
}

#[test]
fn publish_stages_contract_files_without_touching_active_when_validation_is_off() {
    let root = temp_root("stage");
    let layout = Layout::at(&root);
    let routes = vec![route("go-hello", 8101)];

    nginx::publish(&Publication {
        layout: &layout,
        routes: &routes,
        config: nginx::render(&routes, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: None,
        not_found_page: None,
        server_error_page: None,
        validate: false,
    })
    .expect("publish");

    let active = std::fs::read_dir(layout.live()).expect("active tree exists");
    let names: Vec<String> = active
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"routes.conf".to_string()), "{names:?}");
    assert!(names.contains(&"routes.tbl".to_string()), "{names:?}");
    assert_eq!(
        std::fs::read_to_string(layout.live().join("routes.tbl")).unwrap(),
        "go-hello 8101\n"
    );
    assert!(!layout.staging().exists(), "candidate is consumed");
}

#[test]
fn publish_promotes_and_keeps_the_previous_generation() {
    let root = temp_root("promote");
    let layout = Layout::at(&root);

    for (name, port) in [("go-hello", 8101), ("py-worker", 8102)] {
        let routes = vec![route(name, port)];
        nginx::publish(&Publication {
            layout: &layout,
            routes: &routes,
            config: nginx::render(&routes, default_root()),
            bootstrap: String::from("# bootstrap\n"),
            default_server: String::from("# default\n"),
            waking_page: None,
            not_found_page: None,
            server_error_page: None,
            validate: false,
        })
        .expect("publish");
    }

    assert_eq!(
        std::fs::read_to_string(layout.live().join("routes.tbl")).unwrap(),
        "py-worker 8102\n"
    );
    assert_eq!(
        std::fs::read_to_string(layout.previous().join("routes.tbl")).unwrap(),
        "go-hello 8101\n",
        "previous generation is retained for rollback"
    );
    assert!(
        std::fs::symlink_metadata(layout.live())
            .unwrap()
            .file_type()
            .is_symlink(),
        "active must be an atomic symlink"
    );
    assert!(
        std::fs::symlink_metadata(layout.previous())
            .unwrap()
            .file_type()
            .is_symlink(),
        "previous must be a symlink"
    );
}

#[test]
fn failed_validation_leaves_the_live_tree_untouched() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("reject");
    let layout = Layout::at(&root);
    let good = vec![route("go-hello", 8101)];
    nginx::publish(&Publication {
        layout: &layout,
        routes: &good,
        config: nginx::render(&good, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: None,
        not_found_page: None,
        server_error_page: None,
        validate: false,
    })
    .expect("seed");

    let before = std::fs::read_to_string(layout.live().join("routes.tbl")).unwrap();
    let bad = vec![route("other-app", 8102)];
    let failing_nginx = root.join("failing-nginx");
    support::write_script(&failing_nginx, "#!/bin/sh\necho rejected >&2\nexit 1\n");
    std::env::set_var("PLATFORM_NGINX_BIN", &failing_nginx);
    let result = nginx::publish(&Publication {
        layout: &layout,
        routes: &bad,
        config: nginx::render(&bad, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: None,
        not_found_page: None,
        server_error_page: None,
        validate: true,
    });
    std::env::remove_var("PLATFORM_NGINX_BIN");

    assert!(
        result.is_err(),
        "validation must fail without a usable nginx"
    );
    assert_eq!(
        std::fs::read_to_string(layout.live().join("routes.tbl")).unwrap(),
        before,
        "live config must not change when the candidate is rejected"
    );
}

#[test]
fn publish_installs_the_waking_page() {
    let root = temp_root("waking");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let routes = vec![route("go-hello", 8101)];

    nginx::publish(&Publication {
        layout: &layout,
        routes: &routes,
        config: nginx::render(&routes, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: Some((&waking, nginx::WAKING_PAGE)),
        not_found_page: None,
        server_error_page: None,
        validate: false,
    })
    .expect("publish");

    let page = std::fs::read_to_string(waking.join("index.html")).expect("waking page written");
    assert!(page.contains("Waking up"));
    let leftovers: Vec<_> = std::fs::read_dir(&waking)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files must be cleaned up: {leftovers:?}"
    );
}

#[test]
fn publish_skips_rewriting_unchanged_pages() {
    let root = temp_root("waking-unchanged");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let routes = vec![route("go-hello", 8101)];
    let publish = || {
        nginx::publish(&Publication {
            layout: &layout,
            routes: &routes,
            config: nginx::render(&routes, default_root()),
            bootstrap: String::from("# bootstrap\n"),
            default_server: String::from("# default\n"),
            waking_page: Some((&waking, "same page")),
            not_found_page: Some((&waking, "same 404")),
            server_error_page: Some((&waking, "same 500")),
            validate: false,
        })
        .expect("publish");
    };
    publish();
    let index = waking.join("index.html");
    let before = std::fs::metadata(&index).unwrap();
    publish();
    let after = std::fs::metadata(&index).unwrap();
    assert_eq!(
        before.ino(),
        after.ino(),
        "unchanged page must not be rewritten"
    );
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(std::fs::read_to_string(&index).unwrap(), "same page");
}

#[test]
fn reload_failure_restores_live_symlink_and_static_pages() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("reload-rollback");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let first = vec![route("go-hello", 8101)];
    nginx::publish(&Publication {
        layout: &layout,
        routes: &first,
        config: nginx::render(&first, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: Some((&waking, "old waking")),
        not_found_page: Some((&waking, "old 404")),
        server_error_page: Some((&waking, "old 500")),
        validate: false,
    })
    .expect("seed generation");

    let ok_nginx = root.join("ok-nginx");
    let failing_systemctl = root.join("failing-systemctl");
    support::write_script(&ok_nginx, "#!/bin/sh\nexit 0\n");
    support::write_script(&failing_systemctl, "#!/bin/sh\nexit 1\n");
    let second = vec![route("py-worker", 8102)];
    std::env::set_var("PLATFORM_NGINX_BIN", &ok_nginx);
    std::env::set_var("PLATFORM_SYSTEMCTL_BIN", &failing_systemctl);
    let result = nginx::publish(&Publication {
        layout: &layout,
        routes: &second,
        config: nginx::render(&second, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: Some((&waking, "new waking")),
        not_found_page: Some((&waking, "new 404")),
        server_error_page: Some((&waking, "new 500")),
        validate: true,
    });
    std::env::remove_var("PLATFORM_NGINX_BIN");
    std::env::remove_var("PLATFORM_SYSTEMCTL_BIN");

    let err = result.expect_err("reload must fail");
    assert!(err.contains("rolled back"), "{err}");
    assert_eq!(
        std::fs::read_to_string(layout.live().join("routes.tbl")).unwrap(),
        "go-hello 8101\n",
        "live symlink must point at the previous generation"
    );
    assert_eq!(
        std::fs::read_to_string(waking.join("index.html")).unwrap(),
        "old waking"
    );
    assert_eq!(
        std::fs::read_to_string(waking.join("404.html")).unwrap(),
        "old 404"
    );
    assert_eq!(
        std::fs::read_to_string(waking.join("500.html")).unwrap(),
        "old 500"
    );
}

#[test]
fn public_multi_host_config_has_one_default_tls_reject_server() {
    let root = temp_root("multi-tls");
    let cert = root.join("fullchain.pem");
    let key = root.join("privkey.pem");
    support::generate_cert(&key, &cert, "example.test", "example.test", 45);
    let options = platform_nginx::protocol::Options {
        ingress_mode: platform_nginx::protocol::IngressMode::Public,
        tls_mode: platform_nginx::protocol::TlsMode::External,
        acme_dir: root.clone(),
        console_host: Some("console.example.test".into()),
        ..platform_nginx::protocol::Options::default()
    };
    let routes = vec![route("go-hello", 8101), route("py-worker", 8102)];
    let mut certs = BTreeMap::new();
    for host in [
        "go-hello.example.test",
        "py-worker.example.test",
        "console.example.test",
    ] {
        certs.insert(
            host.to_string(),
            nginx::CertOutcome::Ready(nginx::tls::CertPair {
                cert: cert.clone(),
                key: key.clone(),
            }),
        );
    }
    let rendered = nginx::render_generation_with_options(&routes, 7, &options, &certs);
    let default = nginx::bootstrap::default_server_block_for(
        std::path::Path::new("/var/www/waking"),
        platform_nginx::protocol::IngressMode::Public,
        &options.acme_webroot,
        true,
    );
    let combined = format!("events {{}}\nhttp {{\naccess_log off;\n{default}\n{rendered}\n}}\n");
    assert_eq!(
        combined.matches("listen 443 ssl default_server;").count(),
        1
    );
    assert_eq!(
        combined
            .matches("listen [::]:443 ssl default_server;")
            .count(),
        1
    );
    assert_eq!(combined.matches("ssl_reject_handshake on;").count(), 1);
    assert_eq!(combined.matches("listen 443 ssl;").count(), 3);

    let Ok(version) = std::process::Command::new("nginx").arg("-v").output() else {
        return;
    };
    if !version.status.success() {
        return;
    }
    let probe = root.join("probe.conf");
    let pid = root.join("probe.pid");
    let unprivileged = combined
        .lines()
        .filter(|line| !line.trim_start().starts_with("listen [::]"))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("127.0.0.1:80", "127.0.0.1:18080")
        .replace("listen 443", "listen 18443")
        .replace("listen 80", "listen 18080");
    std::fs::write(&probe, unprivileged).unwrap();
    let global = format!("pid {}; error_log stderr;", pid.display());
    let check = std::process::Command::new("nginx")
        .args(["-t", "-g", &global, "-c", probe.to_str().unwrap()])
        .output()
        .expect("run nginx -t");
    assert!(
        check.status.success(),
        "nginx rejected public multi-host config: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn publish_rewrites_the_waking_page_on_change() {
    let root = temp_root("waking-update");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let routes = vec![route("go-hello", 8101)];

    for page in ["first version", "second version"] {
        nginx::publish(&Publication {
            layout: &layout,
            routes: &routes,
            config: nginx::render(&routes, default_root()),
            bootstrap: String::from("# bootstrap\n"),
            default_server: String::from("# default\n"),
            waking_page: Some((&waking, page)),
            not_found_page: None,
            server_error_page: None,
            validate: false,
        })
        .expect("publish");
    }

    assert_eq!(
        std::fs::read_to_string(waking.join("index.html")).unwrap(),
        "second version"
    );
}

#[test]
fn the_catch_all_serves_a_branded_404() {
    let root = temp_root("catch-all").join("www");
    let block = nginx::bootstrap::default_server_block(&root);
    assert!(block.contains("default_server"), "{block}");
    assert!(
        block.contains("listen 127.0.0.1:80 default_server;"),
        "{block}"
    );
    assert!(block.contains("return 404"), "{block}");
    assert!(
        block.contains("error_page 404 =404 /_platform-404.html;"),
        "{block}"
    );
    assert!(block.contains("location / {"), "{block}");
    assert!(block.contains("location = /_platform-404.html"), "{block}");
    assert!(
        block.contains(&format!("root {}", root.display())),
        "{block}"
    );
    assert!(block.contains("try_files /404.html =404;"), "{block}");
    assert_eq!(
        block.matches('{').count(),
        block.matches('}').count(),
        "unbalanced braces break nginx reload: {block}"
    );
}

#[test]
fn the_waking_page_is_not_cacheable() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("Cache-Control \"no-store\""), "{config}");
    assert!(config.contains("Retry-After 2"), "{config}");
}

#[test]
fn client_ip_from_the_edge_is_forwarded() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("geo $trusted_tunnel {"), "{config}");
    assert!(config.contains("127.0.0.1 1;"), "{config}");
    assert!(config.contains("::1 1;"), "{config}");
    assert!(config.contains("$platform_client_ip"), "{config}");
    assert!(config.contains("$platform_forwarded_proto"), "{config}");
    assert!(config.contains("$http_cf_connecting_ip"), "{config}");
    assert!(config.contains("listen 127.0.0.1:80;"), "{config}");
    assert!(!config.contains("listen 80;"), "{config}");
    assert!(
        config.contains("X-Forwarded-Proto $platform_forwarded_proto;"),
        "{config}"
    );
    assert!(
        config.contains("X-Real-IP $platform_client_ip;"),
        "{config}"
    );
    assert!(
        config.contains(
            "add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;"
        ),
        "{config}"
    );
    assert!(
        config.contains("add_header X-Content-Type-Options \"nosniff\" always;"),
        "{config}"
    );
    assert!(
        config.contains("add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;"),
        "{config}"
    );
}

#[test]
fn duplicate_upstreams_are_deduplicated_and_unsafe_paths_rejected() {
    let config = nginx::render(
        &[
            route("go-hello", 8101),
            Route {
                name: Name::new("go-hello").expect("valid"),
                host: platform_domain::Host::new("alt.example.test").expect("valid"),
                port: Port::new(8101).expect("valid"),
            },
        ],
        default_root(),
    );
    assert_eq!(
        config.matches("upstream app_go_hello {").count(),
        1,
        "{config}"
    );
    assert!(nginx::validate_directive_path(std::path::Path::new("/tmp/bad;path")).is_err());
    assert!(nginx::validate_directive_path(std::path::Path::new("/tmp/has space")).is_err());
    assert!(nginx::validate_directive_path(std::path::Path::new("/var/www/waking")).is_ok());
}

#[test]
fn the_rendered_host_is_the_one_it_was_given() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(
        config.contains("server_name go-hello.example.test;"),
        "{config}"
    );
    assert!(!config.contains("apps.invalid"), "{config}");
}

#[test]
fn server_block_keeps_websocket_upgrades_alive() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("proxy_http_version 1.1;"));
    assert!(config.contains("proxy_set_header Upgrade $http_upgrade;"));
    assert!(config.contains("map $http_upgrade $connection_upgrade {"));
    assert!(config.contains("proxy_buffering off;"));
    assert!(
        config.contains("location = /_waking.html"),
        "the waking page must not be internal-only for upgrades"
    );
}

#[test]
fn server_events_are_not_buffered_or_time_boxed() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("proxy_read_timeout 1h;"));
    assert!(config.contains("proxy_buffering off;"));
    assert!(config.contains("proxy_cache off;"));
}

#[test]
fn publish_installs_the_not_found_page() {
    let root = temp_root("not-found");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let routes = vec![route("go-hello", 8101)];

    nginx::publish(&Publication {
        layout: &layout,
        routes: &routes,
        config: nginx::render(&routes, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: None,
        not_found_page: Some((&waking, nginx::NOT_FOUND_PAGE)),
        server_error_page: None,
        validate: false,
    })
    .expect("publish");

    let page = std::fs::read_to_string(waking.join("404.html")).expect("404 page written");
    assert!(page.contains("Nothing here"));
    let leftovers: Vec<_> = std::fs::read_dir(&waking)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files must be cleaned up: {leftovers:?}"
    );
}

#[test]
fn render_uses_the_configured_waking_root() {
    let config = nginx::render(
        &[route("go-hello", 8101)],
        std::path::Path::new("/srv/platform/waking-custom"),
    );
    assert!(
        config.contains("root /srv/platform/waking-custom;"),
        "{config}"
    );
    assert!(
        !config.contains(nginx::bootstrap::WAKING_ROOT),
        "the default waking root must not leak into a configured render: {config}"
    );
}

#[test]
fn server_block_maps_upstream_500s_to_the_error_page() {
    let config = nginx::render(&[route("go-hello", 8101)], default_root());
    assert!(config.contains("proxy_intercept_errors on;"), "{config}");
    assert!(config.contains("error_page 500 =500 /_platform-500.html;"));
    assert!(config.contains("location = /_platform-500.html"));
    assert!(config.contains("Retry-After 5"));
    assert!(config.contains("try_files /500.html =500;"));
}

#[test]
fn publish_installs_the_server_error_page() {
    let root = temp_root("server-error");
    let waking = root.join("www/waking");
    let layout = Layout::at(&root.join("nginx"));
    let routes = vec![route("go-hello", 8101)];

    nginx::publish(&Publication {
        layout: &layout,
        routes: &routes,
        config: nginx::render(&routes, default_root()),
        bootstrap: String::from("# bootstrap\n"),
        default_server: String::from("# default\n"),
        waking_page: None,
        not_found_page: None,
        server_error_page: Some((&waking, nginx::SERVER_ERROR_PAGE)),
        validate: false,
    })
    .expect("publish");

    let page = std::fs::read_to_string(waking.join("500.html")).expect("500 page written");
    assert!(page.contains("Something broke"));
    assert!(page.contains("internal error"));
    let leftovers: Vec<_> = std::fs::read_dir(&waking)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files must be cleaned up: {leftovers:?}"
    );
}
