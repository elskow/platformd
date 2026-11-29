use crate::auth::account::Role;
use crate::auth::password;
use crate::auth::LoginOutcome;
use crate::context::{Api, Session};
use crate::transport::{Request, Response};
use crate::views::AccountPage;
use crate::views::AuthForm;
use crate::views::Nav;
use askama::Template;

mod login;
pub use login::*;
mod setup;
pub use setup::*;
mod account;
pub use account::*;

pub const SESSION_COOKIE: &str = "platformd_session";

pub fn session(api: &Api, request: &Request) -> Option<Session> {
    let id = request.cookie(SESSION_COOKIE)?;
    let now = crate::unix_now();
    let mut guard = api.auth.lock().ok()?;
    let account = guard.account_for(&id, now)?.clone();
    if account.disabled {
        return None;
    }
    let csrf = guard.issue_csrf(&id, now);
    Some(Session { id, account, csrf })
}

pub fn verify_csrf(api: &Api, request: &Request, session: &Session) -> Result<(), Response> {
    let Some(token) = request.form("csrf") else {
        return Err(Response::html_error(
            403,
            "That form did not come from this console.",
            "The request was missing its security token.",
        ));
    };
    let valid = api
        .auth
        .lock()
        .map(|auth| auth.csrf_valid(&token, &session.id, crate::unix_now()))
        .unwrap_or(false);
    if valid {
        Ok(())
    } else {
        Err(Response::html_error(
            403,
            "That form has expired.",
            "Reload the page and try again.",
        ))
    }
}

pub fn require_page(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let unclaimed = api
        .auth
        .lock()
        .map(|auth| auth.accounts.is_empty())
        .unwrap_or(false);
    if unclaimed {
        return Err(Response::redirect("/auth/setup"));
    }
    match session(api, request) {
        Some(current) if current.account.role >= needed => Ok(current),
        Some(_) => Err(Response::html_error(
            403,
            "You do not have access to that.",
            "This page needs a higher role.",
        )),
        None => Err(Response::redirect(&format!(
            "/auth/login?next={}",
            url_encode(&request.path)
        ))),
    }
}

pub fn require_api(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let unclaimed = api
        .auth
        .lock()
        .map(|auth| auth.accounts.is_empty())
        .unwrap_or(false);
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

pub fn nav_for(current: &Session, active: &'static str) -> Nav {
    Nav::for_account(&current.account, current.csrf.clone(), active)
}

fn with_auth(api: &Api, f: impl FnOnce(&crate::auth::AuthState) -> Response) -> Response {
    match api.auth.lock() {
        Ok(auth) => f(&auth),
        Err(_) => Response::error(500, "auth state unavailable"),
    }
}

fn with_auth_mut<T>(
    api: &Api,
    f: impl FnOnce(&mut crate::auth::AuthState) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = api
        .auth
        .lock()
        .map_err(|_| "auth state unavailable".to_string())?;
    let result = f(&mut guard);
    if result.is_ok() {
        persist_locked(api, &guard);
    }
    result
}

pub fn persist_locked(api: &Api, auth: &crate::auth::AuthState) {
    let accounts_path = api.home.join(&api.config.paths.accounts);
    let sessions_path = api.home.join(&api.config.paths.sessions);
    let audit_path = api.home.join(&api.config.paths.audit);
    if let Err(e) = auth.accounts.store(&accounts_path) {
        eprintln!("platformd: cannot store accounts: {e}");
    }
    if let Err(e) = auth.sessions.store(&sessions_path) {
        eprintln!("platformd: cannot store sessions: {e}");
    }
    if let Err(e) = auth.audit.store(&audit_path) {
        eprintln!("platformd: cannot store audit log: {e}");
    }
}

pub fn persist(api: &Api) {
    if let Ok(auth) = api.auth.lock() {
        persist_locked(api, &auth);
    }
}

fn render(form: &AuthForm) -> Response {
    use askama::Template as _;
    match form.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}

fn session_cookie(id: &str, secure: bool) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        crate::context::SESSION_MAX_AGE_SECS
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

fn clear_cookie(secure: bool) -> String {
    let mut cookie = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

pub fn safe_next(request: &Request) -> String {
    let raw = request
        .form("next")
        .or_else(|| request.query_value("next").map(str::to_string))
        .unwrap_or_else(|| "/".into());
    let clean = raw.starts_with('/')
        && !raw.starts_with("//")
        && !raw.contains('\\')
        && raw.bytes().all(|byte| byte > 0x20 && byte < 0x7f);
    if clean {
        raw
    } else {
        "/".into()
    }
}

fn url_encode(raw: &str) -> String {
    raw.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}
