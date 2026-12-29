pub(crate) use crate::auth::account::Role;
use crate::auth::LoginOutcome;
use crate::context::{Api, Session};
use crate::transport::{Request, Response};

mod login;
pub use login::*;
mod setup;
pub use setup::*;

pub const SESSION_COOKIE: &str = "platformd_session";

pub fn session(api: &Api, request: &Request) -> Option<Session> {
    let id = request.cookie(SESSION_COOKIE)?;
    let now = crate::unix_now();

    let guard = api.auth.read().ok()?;
    let account = guard.account_for(&id, now)?.clone();
    if account.disabled {
        return None;
    }
    if let Some(csrf) = guard.csrf_for(&id, now) {
        return Some(Session { id, account, csrf });
    }
    drop(guard);
    let csrf = api.auth.write().ok()?.issue_csrf(&id, now);
    Some(Session { id, account, csrf })
}

pub fn verify_csrf(api: &Api, request: &Request, session: &Session) -> Result<(), Response> {
    let Some(token) = request
        .header("x-csrf-token")
        .map(str::to_owned)
        .or_else(|| request.form("csrf"))
    else {
        return Err(csrf_missing(request));
    };
    let valid = api
        .auth
        .read()
        .is_ok_and(|auth| auth.csrf_valid(&token, &session.id, crate::unix_now()));
    if valid {
        Ok(())
    } else {
        Err(csrf_expired(request))
    }
}

fn csrf_missing(request: &Request) -> Response {
    if request.path.starts_with("/api/") {
        Response::error(403, "missing security token")
    } else {
        Response::error(
            403,
            "That form did not come from this console. The request was missing its security token.",
        )
    }
}

fn csrf_expired(request: &Request) -> Response {
    if request.path.starts_with("/api/") {
        Response::error(403, "security token expired; reload and try again")
    } else {
        Response::error(403, "That form has expired. Reload the page and try again.")
    }
}

pub fn require_page_csrf(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let current = require_page(api, request, needed)?;
    verify_csrf(api, request, &current)?;
    Ok(current)
}

pub fn require_page(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let unclaimed = api.auth.read().is_ok_and(|auth| auth.accounts.is_empty());
    if unclaimed {
        return Err(Response::redirect("/auth/setup"));
    }
    match session(api, request) {
        Some(current) if current.account.role >= needed => Ok(current),
        Some(current) if request.method == "GET" => Err(forbidden_page(&current, needed)),
        Some(_) => Err(Response::error(
            403,
            "You do not have access to that. This page needs a higher role.",
        )),
        None => Err(Response::redirect(&format!(
            "/auth/login?next={}",
            url_encode(&request.path)
        ))),
    }
}

fn forbidden_page(current: &Session, needed: Role) -> Response {
    let role = current.account.role.as_str();
    let required = needed.as_str();
    let user = html_escape(&current.account.username);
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
        body,
        headers: vec![("Cache-Control".into(), "no-cache".into())],
    }
}

fn html_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn require_api(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let unclaimed = api.auth.read().is_ok_and(|auth| auth.accounts.is_empty());
    if unclaimed {
        return Err(Response::error(
            401,
            "no owner exists yet; finish /auth/setup",
        ));
    }
    match session(api, request) {
        Some(current) if current.account.role >= needed => Ok(current),
        Some(_) => Err(Response::error(403, "insufficient role")),
        None => Err(Response::error(401, "sign in required")),
    }
}

pub fn require_api_write(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let current = require_api(api, request, needed)?;
    if request.method != "GET" {
        verify_csrf(api, request, &current)?;
    }
    Ok(current)
}

pub(crate) fn authenticate(
    api: &Api,
    request: &Request,
    username: &str,
    password: &str,
) -> Result<LoginOutcome, Response> {
    let now = crate::unix_now();
    let attempt = {
        let mut guard = api
            .auth
            .write()
            .map_err(|_| Response::error(500, "auth state unavailable"))?;
        crate::auth::login_prepare(&mut guard, username, now, request.client_ip)
    };
    let Ok(proof) = crate::auth::login_check(&attempt, password) else {
        if let Ok(mut guard) = api.auth.write() {
            crate::auth::login_refund(&mut guard, &attempt);
        }
        return Err(Response::error(503, "sign-in is temporarily unavailable"));
    };
    let mut guard = api
        .auth
        .write()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    let outcome = crate::auth::login_finish(&mut guard, attempt, proof, now);
    drop(guard);
    persist(api);
    Ok(outcome)
}

/// How an account comes into existence before it signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provision {
    Owner,
    Viewer,
}

/// Why provisioning could not complete. Call sites decide how to render it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProvisionError {
    Message(String),
    Unavailable,
    State,
}

impl ProvisionError {
    pub(crate) fn message(&self) -> &str {
        match self {
            ProvisionError::Message(message) => message,
            ProvisionError::Unavailable => "sign-in is temporarily unavailable",
            ProvisionError::State => "auth state unavailable",
        }
    }

    pub(crate) fn status(&self) -> u16 {
        match self {
            ProvisionError::Message(_) => 400,
            ProvisionError::Unavailable => 503,
            ProvisionError::State => 500,
        }
    }
}

impl LoginOutcome {
    pub(crate) fn refusal_message(&self) -> Option<String> {
        match self {
            LoginOutcome::Session(_) => None,
            LoginOutcome::Rejected => Some("Invalid username or password.".to_string()),
            LoginOutcome::Locked { retry_after_secs } => Some(format!(
                "Too many attempts. Try again in {retry_after_secs} seconds."
            )),
        }
    }
}

/// Create the account, then sign it in.
///
/// Creation and the session write are atomic; the expensive proof runs between
/// them with no lock held, so an admin signup cannot stall every request.
pub(crate) fn provision_and_sign_in(
    api: &Api,
    _request: &Request,
    username: &str,
    password: &str,
    kind: Provision,
) -> Result<String, ProvisionError> {
    let now = crate::unix_now();
    let normalised = crate::auth::account::validate_username(username)
        .map_err(|e| ProvisionError::Message(e.to_string()))?;
    crate::auth::account::validate_password(password, crate::auth::accounts::MIN_PASSWORD_LEN)
        .map_err(|e| ProvisionError::Message(e.to_string()))?;
    {
        let guard = api.auth.read().map_err(|_| ProvisionError::State)?;
        match kind {
            Provision::Owner => {
                if !guard.accounts.is_empty() {
                    return Err(ProvisionError::Message(
                        "setup is already complete".to_string(),
                    ));
                }
            }
            Provision::Viewer => {
                if !guard.allow_registration {
                    return Err(ProvisionError::Message(
                        "registration is closed".to_string(),
                    ));
                }
                if guard.accounts.get(&normalised).is_some() {
                    return Err(ProvisionError::Message(
                        crate::auth::AccountError::UsernameTaken(normalised).to_string(),
                    ));
                }
            }
        }
    }
    let hash = crate::auth::hash_password(password).map_err(|_| ProvisionError::Unavailable)?;

    with_auth_mut(api, |auth| {
        let role = match kind {
            Provision::Owner => {
                if !auth.accounts.is_empty() {
                    return Err("setup is already complete".to_string());
                }
                Role::Owner
            }
            Provision::Viewer => {
                if !auth.allow_registration {
                    return Err("registration is closed".to_string());
                }
                Role::Viewer
            }
        };
        let created = auth
            .accounts
            .register_hashed(&normalised, hash, role, now)
            .map_err(|e| e.to_string())?
            .username
            .clone();
        let action = match kind {
            Provision::Owner => "created the first owner",
            Provision::Viewer => "registered",
        };
        auth.audit
            .record(&created, action, Some(&created), None, now);
        let id = auth.sessions.create(&created, now, auth.session_ttl_secs);
        let _ = auth.issue_csrf(&id, now);
        auth.audit.record(&created, "signed in", None, None, now);
        Ok(id)
    })
    .map_err(ProvisionError::Message)
}

pub(crate) fn with_auth_mut<T>(
    api: &Api,
    f: impl FnOnce(&mut crate::auth::AuthState) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = api
        .auth
        .write()
        .map_err(|_| "auth state unavailable".to_string())?;
    let result = f(&mut guard);
    drop(guard);
    if result.is_ok() {
        persist(api);
    }
    result
}

pub fn persist(api: &Api) {
    match api.auth.read() {
        Ok(auth) => auth.persist(),
        Err(_) => eprintln!("platformd: auth state is poisoned; not persisting"),
    }
}

fn render_error(screen: &'static str, next: &str, message: &str) -> Response {
    Response::redirect(&format!(
        "/auth/{screen}?next={}&error={}",
        url_encode(next),
        url_encode(message)
    ))
}

fn auth_shell(request: &Request) -> Response {
    let _ = request;
    Response::html(crate::views::assets::auth())
}

pub(crate) fn session_cookie(id: &str, api: &Api) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        api.session_ttl_secs()
    );
    if api.secure_cookies {
        cookie.push_str("; Secure");
    }
    cookie
}

fn clear_cookie(api: &Api) -> String {
    let mut cookie = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if api.secure_cookies {
        cookie.push_str("; Secure");
    }
    cookie
}

fn url_encode(raw: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            other => {
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}
