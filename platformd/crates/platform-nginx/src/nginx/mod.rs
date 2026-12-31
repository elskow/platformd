use crate::protocol::{IngressMode, Options};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

pub mod bootstrap;
pub mod command;
pub mod pages;
pub mod routes;
pub mod tls;

pub use routes::{publish, Layout, Publication};
pub use tls::{CertOutcome, IssuePolicy};

pub fn validate_directive_path(path: &Path) -> Result<(), String> {
    let raw = path
        .to_str()
        .ok_or_else(|| format!("path is not valid UTF-8: {}", path.display()))?;
    if raw.is_empty() {
        return Err("path must not be empty".to_string());
    }
    if raw.chars().any(|ch| {
        ch.is_whitespace()
            || ch.is_control()
            || matches!(ch, ';' | '{' | '}' | '"' | '\'' | '$' | '\\')
    }) {
        return Err(format!(
            "path contains unsafe nginx directive characters: {raw:?}"
        ));
    }
    Ok(())
}

pub fn render(routes: &[platform_domain::Route], waking_root: &Path) -> String {
    render_generation(routes, 0, waking_root)
}

pub fn render_generation(
    routes: &[platform_domain::Route],
    generation: u64,
    waking_root: &Path,
) -> String {
    let options = Options {
        waking_root: waking_root.to_path_buf(),
        ..Options::default()
    };
    render_generation_with_options(routes, generation, &options, &BTreeMap::new())
}

pub fn render_generation_with_options(
    routes: &[platform_domain::Route],
    generation: u64,
    options: &Options,
    certs: &BTreeMap<String, CertOutcome>,
) -> String {
    let mut out =
        format!("# rendered by platform-nginx for generation {generation}; do not edit\n");
    out.push_str(UPGRADE_MAP);
    if options.ingress_mode == IngressMode::Tunnel {
        out.push_str(CLOUDFLARE_MAPS);
    }

    let mut upstreams = BTreeSet::new();
    for route in routes {
        let upstream = format!("app_{}", route.name.as_str().replace('-', "_"));
        let host = route.host.to_string();
        let cert = certs.get(&host);
        out.push_str(&app_server_block(
            &upstream,
            &host,
            &format!("127.0.0.1:{}", route.port.get()),
            options,
            cert,
            &mut upstreams,
            ErrorPages::Intercept,
        ));
    }

    if let Some(console_host) = options.console_host.as_deref() {
        let cert = certs.get(console_host);
        out.push_str(&app_server_block(
            "platformd_console",
            console_host,
            &options.console_upstream,
            options,
            cert,
            &mut upstreams,
            ErrorPages::Passthrough,
        ));
    }

    if let Some(bind) = options.status_bind.as_deref() {
        out.push_str(&bootstrap::status_block(bind));
    }

    out
}

pub fn validate_route_hosts(
    options: &Options,
    routes: &[platform_domain::Route],
) -> Result<(), String> {
    let Some(console_host) = options.console_host.as_deref() else {
        return Ok(());
    };
    let console_host = console_host.trim_end_matches('.').to_ascii_lowercase();
    for route in routes {
        let host = route.host.to_string();
        if host.trim_end_matches('.').to_ascii_lowercase() == console_host {
            return Err(format!(
                "route host {host} conflicts with console_host {console_host}"
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ErrorPages {
    Intercept,
    Passthrough,
}

fn app_server_block(
    upstream: &str,
    host: &str,
    target: &str,
    options: &Options,
    cert: Option<&CertOutcome>,
    upstreams: &mut BTreeSet<String>,
    error_pages: ErrorPages,
) -> String {
    let mut block = String::new();
    if upstreams.insert(upstream.to_string()) {
        let _ = write!(
            block,
            "upstream {upstream} {{\n  server {target};\n  keepalive 16;\n}}\n"
        );
    }
    let waking_root = options.waking_root.display();
    let (error_directives, error_locations) = match error_pages {
        ErrorPages::Intercept => (
            "    proxy_intercept_errors on;\n    error_page 500 =500 /_platform-500.html;\n    error_page 502 504 =503 /_waking.html;\n",
            format!(
                "  location = /_waking.html {{\n    internal;\n    add_header Retry-After 2 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /index.html =503;\n  }}\n  location = /_platform-500.html {{\n    internal;\n    add_header Retry-After 5 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /500.html =500;\n  }}\n"
            ),
        ),
        ErrorPages::Passthrough => ("", String::new()),
    };

    match options.ingress_mode {
        IngressMode::Tunnel => {
            let _ = write!(
                block,
                "server {{\n  listen 127.0.0.1:80;\n  server_name {host};\n  add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n  add_header X-Content-Type-Options \"nosniff\" always;\n  add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;\n  location / {{\n    proxy_pass http://{upstream};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto $platform_forwarded_proto;\n    proxy_set_header X-Real-IP $platform_client_ip;\n    proxy_set_header X-Forwarded-For $platform_client_ip;\n{error_directives}  }}\n{error_locations}}}\n"
            );
        }
        IngressMode::Public => {
            let acme = options.acme_webroot.display();
            if let Some(CertOutcome::Ready(pair)) = cert {
                let _ = write!(
                    block,
                    "server {{\n  listen 80;\n  listen [::]:80;\n  server_name {host};\n  location ^~ /.well-known/acme-challenge/ {{\n    root {acme};\n    default_type text/plain;\n  }}\n  location / {{\n    return 301 https://$host$request_uri;\n  }}\n}}\nserver {{\n  listen 443 ssl;\n  listen [::]:443 ssl;\n  http2 on;\n  server_name {host};\n  ssl_certificate {cert};\n  ssl_certificate_key {key};\n  ssl_protocols TLSv1.2 TLSv1.3;\n  ssl_session_timeout 1d;\n  ssl_session_cache shared:PlatformTLS:10m;\n  add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n  add_header X-Content-Type-Options \"nosniff\" always;\n  add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;\n  location / {{\n    proxy_pass http://{upstream};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto https;\n    proxy_set_header X-Real-IP $remote_addr;\n    proxy_set_header X-Forwarded-For $remote_addr;\n{error_directives}  }}\n{error_locations}}}\n",
                    cert = pair.cert.display(),
                    key = pair.key.display(),
                );
            } else {
                let _ = write!(
                    block,
                    "server {{\n  listen 80;\n  listen [::]:80;\n  server_name {host};\n  add_header X-Content-Type-Options \"nosniff\" always;\n  add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;\n  location ^~ /.well-known/acme-challenge/ {{\n    root {acme};\n    default_type text/plain;\n  }}\n  location / {{\n    proxy_pass http://{upstream};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto http;\n    proxy_set_header X-Real-IP $remote_addr;\n    proxy_set_header X-Forwarded-For $remote_addr;\n{error_directives}  }}\n{error_locations}}}\n"
                );
            }
        }
    }
    block
}

const UPGRADE_MAP: &str =
    "map $http_upgrade $connection_upgrade {\n  default upgrade;\n  ''      '';\n}\n\n";

const CLOUDFLARE_MAPS: &str = "\
geo $trusted_tunnel {\n\
  default 0;\n\
  127.0.0.1 1;\n\
  ::1 1;\n\
}\n\n\
map \"$trusted_tunnel:$http_cf_connecting_ip\" $platform_client_ip {\n\
  default $remote_addr;\n\
  ~^1:(.+)$ $1;\n\
}\n\n\
map \"$trusted_tunnel:$http_x_forwarded_proto\" $platform_forwarded_proto {\n\
  default $scheme;\n\
  \"1:http\" http;\n\
  \"1:https\" https;\n\
}\n\n";

pub const WAKING_PAGE: &str = include_str!("../../pages/waking.html");

pub const NOT_FOUND_PAGE: &str = include_str!("../../pages/not-found.html");

pub const SERVER_ERROR_PAGE: &str = include_str!("../../pages/server-error.html");
