pub mod bootstrap;
pub mod routes;

pub use routes::{publish, Layout, Publication};

pub fn render(routes: &[platform_core::Route]) -> String {
    render_generation(routes, 0)
}

pub fn render_generation(routes: &[platform_core::Route], generation: u64) -> String {
    let mut out =
        format!("# rendered by platform-helper for generation {generation}; do not edit\n");
    for route in routes {
        out.push_str(&server_block(route));
    }
    out
}

fn server_block(route: &platform_core::Route) -> String {
    format!(
        "server {{\n  listen 80;\n  server_name {host};\n  location / {{\n    proxy_pass http://127.0.0.1:{port};\n    proxy_set_header X-Forwarded-Proto $http_x_forwarded_proto;\n    proxy_set_header X-Real-IP $http_cf_connecting_ip;\n    proxy_set_header X-Forwarded-For $http_cf_connecting_ip;\n    error_page 502 504 =503 /_waking.html;\n  }}\n  location = /_waking.html {{\n    internal;\n    add_header Retry-After 2 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /index.html =503;\n  }}\n}}\n",
        host = route.host,
        port = route.port.get(),
        waking_root = bootstrap::WAKING_ROOT
    )
}

pub const WAKING_PAGE: &str = r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Waking up</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>
:root { color-scheme: light dark; }
body { font: 16px/1.6 system-ui, sans-serif; display: grid; place-content: center; min-height: 100vh; margin: 0; text-align: center; }
p { max-width: 28rem; opacity: .8; }
</style></head>
<body>
<h1>Waking up</h1>
<p id="status">Starting the app&hellip;</p>
<script>
const STATUS_URL = "/_platform/gen";
const started = Date.now();
const GIVE_UP_MS = 60000;
let delay = 300;

async function poll() {
  try {
    const response = await fetch(location.href, { cache: "no-store" });
    if (response.ok) { location.reload(); return; }
  } catch (e) {}
  if (Date.now() - started > GIVE_UP_MS) {
    document.getElementById("status").textContent = "This app is unavailable right now. Try again later.";
    return;
  }
  delay = Math.min(delay * 1.5, 2000);
  setTimeout(poll, delay);
}
setTimeout(poll, delay);
</script>
</body></html>"##;
