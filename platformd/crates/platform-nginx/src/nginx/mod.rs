use std::collections::BTreeSet;
use std::fmt::Write as _;

pub mod bootstrap;
pub mod routes;

pub use routes::{publish, Layout, Publication};

pub fn validate_directive_path(path: &std::path::Path) -> Result<(), String> {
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

pub fn render(routes: &[platform_domain::Route], waking_root: &std::path::Path) -> String {
    render_generation(routes, 0, waking_root)
}

pub fn render_generation(
    routes: &[platform_domain::Route],
    generation: u64,
    waking_root: &std::path::Path,
) -> String {
    let mut out =
        format!("# rendered by platform-nginx for generation {generation}; do not edit\n");
    out.push_str(UPGRADE_MAP);
    out.push_str(CLOUDFLARE_MAPS);
    let mut upstreams = BTreeSet::new();
    for route in routes {
        out.push_str(&server_block(route, waking_root, &mut upstreams));
    }
    out
}

fn server_block(
    route: &platform_domain::Route,
    waking_root: &std::path::Path,
    upstreams: &mut BTreeSet<String>,
) -> String {
    let upstream = format!("app_{}", route.name.as_str().replace('-', "_"));
    let mut block = String::new();
    if upstreams.insert(upstream.clone()) {
        let _ = write!(
            block,
            "upstream {upstream} {{\n  server 127.0.0.1:{port};\n  keepalive 16;\n}}\n",
            port = route.port.get()
        );
    }
    let _ = write!(
        block,
        "server {{\n  listen 127.0.0.1:80;\n  server_name {host};\n  add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n  add_header X-Content-Type-Options \"nosniff\" always;\n  add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;\n  location / {{\n    proxy_pass http://{upstream};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto $platform_forwarded_proto;\n    proxy_set_header X-Real-IP $platform_client_ip;\n    proxy_set_header X-Forwarded-For $platform_client_ip;\n    proxy_intercept_errors on;\n    error_page 500 =500 /_platform-500.html;\n    error_page 502 504 =503 /_waking.html;\n  }}\n  location = /_waking.html {{\n    internal;\n    add_header Retry-After 2 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /index.html =503;\n  }}\n  location = /_platform-500.html {{\n    internal;\n    add_header Retry-After 5 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /500.html =500;\n  }}\n}}\n",
        host = route.host,
        waking_root = waking_root.display()
    );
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
