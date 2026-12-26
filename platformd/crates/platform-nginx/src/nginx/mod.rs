pub mod bootstrap;
pub mod routes;

pub use routes::{publish, Layout, Publication};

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
    for route in routes {
        out.push_str(&server_block(route, waking_root));
    }
    out
}

fn server_block(route: &platform_domain::Route, waking_root: &std::path::Path) -> String {
    let upstream = format!("app_{}", route.name.as_str().replace('-', "_"));
    format!(
        "upstream {upstream} {{\n  server 127.0.0.1:{port};\n  keepalive 16;\n}}\nserver {{\n  listen 80;\n  server_name {host};\n  location / {{\n    proxy_pass http://{upstream};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto $http_x_forwarded_proto;\n    proxy_set_header X-Real-IP $http_cf_connecting_ip;\n    proxy_set_header X-Forwarded-For $http_cf_connecting_ip;\n    proxy_intercept_errors on;\n    error_page 500 =500 /_platform-500.html;\n    error_page 502 504 =503 /_waking.html;\n  }}\n  location = /_waking.html {{\n    internal;\n    add_header Retry-After 2 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /index.html =503;\n  }}\n  location = /_platform-500.html {{\n    internal;\n    add_header Retry-After 5 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /500.html =500;\n  }}\n}}\n",
        host = route.host,
        port = route.port.get(),
        waking_root = waking_root.display()
    )
}

const UPGRADE_MAP: &str =
    "map $http_upgrade $connection_upgrade {\n  default upgrade;\n  ''      '';\n}\n\n";

pub const WAKING_PAGE: &str = include_str!("../../pages/waking.html");

pub const NOT_FOUND_PAGE: &str = include_str!("../../pages/not-found.html");

pub const SERVER_ERROR_PAGE: &str = include_str!("../../pages/server-error.html");
