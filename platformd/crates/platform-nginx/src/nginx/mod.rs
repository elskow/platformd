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
    format!(
        "server {{\n  listen 80;\n  server_name {host};\n  location / {{\n    proxy_pass http://127.0.0.1:{port};\n    proxy_http_version 1.1;\n    proxy_set_header Upgrade $http_upgrade;\n    proxy_set_header Connection $connection_upgrade;\n    proxy_buffering off;\n    proxy_cache off;\n    proxy_read_timeout 1h;\n    proxy_send_timeout 1h;\n    proxy_set_header Host $host;\n    proxy_set_header X-Forwarded-Proto $http_x_forwarded_proto;\n    proxy_set_header X-Real-IP $http_cf_connecting_ip;\n    proxy_set_header X-Forwarded-For $http_cf_connecting_ip;\n    error_page 502 504 =503 /_waking.html;\n  }}\n  location = /_waking.html {{\n    internal;\n    add_header Retry-After 2 always;\n    add_header Cache-Control \"no-store\" always;\n    root {waking_root};\n    try_files /index.html =503;\n  }}\n}}\n",
        host = route.host,
        port = route.port.get(),
        waking_root = waking_root.display()
    )
}

const UPGRADE_MAP: &str =
    "map $http_upgrade $connection_upgrade {\n  default upgrade;\n  ''      close;\n}\n\n";

pub const WAKING_PAGE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Waking up</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>
:root { color-scheme: light dark; --bg:#fafafa; --surface:#fff; --border:#e5e5e7; --fg:#0a0a0a; --muted:#71717a; --radius:10px; }
@media (prefers-color-scheme: dark) { :root { --bg:#000; --surface:#0c0c0d; --border:#232326; --fg:#fafafa; --muted:#8b8b93; } }
* { box-sizing: border-box; }
body { margin:0; min-height:100vh; display:grid; place-items:center; padding:1.5rem;
  font:13px/1.5 "Inter", system-ui, -apple-system, "Segoe UI", sans-serif;
  background:var(--bg); color:var(--fg); -webkit-font-smoothing:antialiased; }
.panel { width:min(24rem,100%); background:var(--surface); border:1px solid var(--border);
  border-radius:var(--radius); padding:1.5rem 1.4rem; }
.brand { display:flex; align-items:center; gap:.5rem; font-weight:600; font-size:13px; margin-bottom:1.1rem; }
.mark { width:22px; height:22px; display:grid; place-items:center; border-radius:6px;
  background:var(--fg); color:var(--bg); font-size:11px; font-weight:700; }
h1 { font-size:15px; font-weight:600; margin:0 0 .25rem; letter-spacing:-.01em; }
#status { margin:0; color:var(--muted); font-size:12.5px; }
.bar { margin-top:1.1rem; height:3px; background:var(--border); border-radius:999px; overflow:hidden; }
.bar span { display:block; height:100%; width:40%; background:var(--fg); border-radius:999px;
  animation:slide 1.6s ease-in-out infinite; }
@keyframes slide { 0% { transform:translateX(-100%); } 100% { transform:translateX(350%); } }
@media (prefers-reduced-motion: reduce) { .bar span { animation:none; width:100%; opacity:.4; } }
</style></head>
<body><div class="panel">
<div class="brand"><span class="mark">p</span><span>platformd</span></div>
<h1>Waking the app up</h1>
<p id="status">Starting the container&hellip;</p>
<div class="bar"><span></span></div>
</div>
<script>
const started = Date.now();
const GIVE_UP_MS = 60000;
let delay = 300;
async function poll() {
  try {
    const response = await fetch(location.href, { cache: "no-store" });
    if (response.ok) { location.reload(); return; }
  } catch (e) {}
  if (Date.now() - started > GIVE_UP_MS) {
    document.getElementById("status").textContent = "This app is unavailable right now. Try again in a moment.";
    document.querySelector(".bar span").style.animation = "none";
    return;
  }
  delay = Math.min(delay * 1.5, 2000);
  setTimeout(poll, delay);
}
setTimeout(poll, delay);
</script></body></html>"#;

pub const NOT_FOUND_PAGE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Not found</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>
:root { color-scheme: light dark; --bg:#fafafa; --surface:#fff; --border:#e5e5e7; --fg:#0a0a0a; --muted:#71717a; --radius:10px; }
@media (prefers-color-scheme: dark) { :root { --bg:#000; --surface:#0c0c0d; --border:#232326; --fg:#fafafa; --muted:#8b8b93; } }
* { box-sizing: border-box; }
body { margin:0; min-height:100vh; display:grid; place-items:center; padding:1.5rem;
  font:13px/1.5 "Inter", system-ui, -apple-system, "Segoe UI", sans-serif;
  background:var(--bg); color:var(--fg); -webkit-font-smoothing:antialiased; }
.panel { width:min(24rem,100%); background:var(--surface); border:1px solid var(--border);
  border-radius:var(--radius); padding:1.5rem 1.4rem; }
.brand { display:flex; align-items:center; gap:.5rem; font-weight:600; font-size:13px; margin-bottom:1.1rem; }
.mark { width:22px; height:22px; display:grid; place-items:center; border-radius:6px;
  background:var(--fg); color:var(--bg); font-size:11px; font-weight:700; }
h1 { font-size:15px; font-weight:600; margin:0 0 .25rem; letter-spacing:-.01em; }
p { margin:0; color:var(--muted); font-size:12.5px; }
</style></head>
<body><div class="panel">
<div class="brand"><span class="mark">p</span><span>platformd</span></div>
<h1>Nothing here</h1>
<p>No app answers this address. Check the hostname and try again.</p>
</div></body></html>"#;
