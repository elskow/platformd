use crate::protocol::IngressMode;
use std::path::Path;

pub const BOOTSTRAP_PORT: u16 = 8081;
pub const WAKING_ROOT: &str = "/var/www/waking";

pub fn default_server_block(waking_root: &Path) -> String {
    default_server_block_for(
        waking_root,
        IngressMode::Tunnel,
        Path::new(crate::protocol::DEFAULT_ACME_WEBROOT),
        false,
    )
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the renderer receives the public TLS readiness decision as one explicit bool"
)]
pub fn default_server_block_for(
    waking_root: &Path,
    ingress_mode: IngressMode,
    acme_webroot: &Path,
    has_ready_tls: bool,
) -> String {
    match ingress_mode {
        IngressMode::Tunnel => format!(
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
        ),
        IngressMode::Public => {
            let mut block = format!(
                r#"server {{
  listen 80 default_server;
  listen [::]:80 default_server;
  server_name _;
  add_header Cache-Control "no-store" always;
  location ^~ /.well-known/acme-challenge/ {{
    root {acme};
    default_type text/plain;
  }}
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
                root = waking_root.display(),
                acme = acme_webroot.display(),
            );
            if has_ready_tls {
                block.push_str(
                    r"

server {
  listen 443 ssl default_server;
  listen [::]:443 ssl default_server;
  server_name _;
  ssl_reject_handshake on;
}
",
                );
            }
            block
        }
    }
}

pub fn status_block(bind_addr: &str) -> String {
    format!(
        r"server {{
  listen {bind_addr};
  server_name _;
  location = /nginx_status {{
    stub_status;
    access_log off;
  }}
  location / {{
    return 404;
  }}
}}
"
    )
}

pub fn bootstrap_block(live_dir: &Path, waking_root: &Path) -> String {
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
