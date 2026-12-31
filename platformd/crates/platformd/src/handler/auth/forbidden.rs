use super::Role;
use crate::transport::Response;

pub(super) fn page(role: Role, username: &str, needed: Role) -> Response {
    let user = html_escape(username);
    let required = needed.as_str();
    let role = role.as_str();
    let body = format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="robots" content="noindex,nofollow" />
    <meta name="viewport" content="width=device-width,initial-scale=1" />
    <title>Access restricted - platformd</title>
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <script>try{{var t=localStorage.getItem("platformd-theme")||localStorage.getItem("theme");if(t==="light")document.documentElement.dataset.theme="light"}}catch(e){{}}</script>
    <style>
      :root{{--bg:#000;--surface:#0c0c0d;--border:#232326;--fg:#fafafa;--muted:#a1a1aa;--accent:#fafafa;--accent-fg:#0a0a0a}}
      html[data-theme="light"]{{--bg:#fafafa;--surface:#fff;--border:#e5e5e7;--fg:#0a0a0a;--muted:#52525b;--accent:#0a0a0a;--accent-fg:#fff}}
      body{{margin:0;min-height:100vh;display:grid;place-items:center;padding:24px;background:var(--bg);color:var(--fg);font:14px/1.5 ui-sans-serif,system-ui,-apple-system,sans-serif}}
      main{{width:min(420px,100%);border:1px solid var(--border);border-radius:10px;background:var(--surface);padding:24px}}
      h1{{margin:0 0 8px;font-size:18px;font-weight:600}}
      p{{margin:0 0 18px;color:var(--muted);font-size:13.5px}}
      code{{font-family:ui-monospace,Menlo,Consolas,monospace;color:var(--fg)}}
      .actions{{display:flex;gap:10px;flex-wrap:wrap}}
      a{{display:inline-flex;align-items:center;height:34px;padding:0 14px;border-radius:6px;font-size:13px;font-weight:500;text-decoration:none}}
      .primary{{background:var(--accent);color:var(--accent-fg)}}
      .ghost{{border:1px solid var(--border);color:var(--fg)}}
    </style>
  </head>
  <body>
    <main role="alert">
      <h1>Access restricted</h1>
      <p>Signed in as <code>{user}</code> (<code>{role}</code>). This page requires the <code>{required}</code> role.</p>
      <div class="actions">
        <a class="primary" href="/">Back to dashboard</a>
        <a class="ghost" href="/apps">View apps</a>
      </div>
    </main>
  </body>
</html>"#
    );
    Response {
        status: 403,
        content_type: "text/html; charset=utf-8",
        body: body.into(),
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}

fn html_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
