pub const BOOTSTRAP_PORT: u16 = 8081;
pub const WAKING_ROOT: &str = "/var/www/waking";

pub fn default_server_block(waking_root: &std::path::Path) -> String {
    format!(
        r#"server {{
  listen 127.0.0.1:80 default_server;
  server_name _;
  add_header Cache-Control "no-store" always;
  error_page 404 =404 /_platform-404.html;
  location = /_platform-404.html {{
    internal;
    root {root};
    try_files /404.html =404;
  }}
  location / {{
    return 404;
  }}
}}"#,
        root = waking_root.display()
    )
}

pub fn bootstrap_block(live_dir: &std::path::Path, waking_root: &std::path::Path) -> String {
    format!(
        r"server {{
  listen 127.0.0.1:{BOOTSTRAP_PORT};
  server_name _;
  location = /_platform/gen {{
    alias {live_dir}/routes.tbl;
    default_type text/plain;
  }}
  location = /_platform/waking {{
    root {waking_root};
    try_files /index.html =404;
  }}
}}
",
        live_dir = live_dir.display(),
        waking_root = waking_root.display()
    )
}
