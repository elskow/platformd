use crate::auth::account::Role;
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
    // Read lock: authentication must not serialise every concurrent request.
    // Every request after the first for a session takes only this shared lock;
    // the exclusive lock is used once, to mint the session's first CSRF token.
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
    // One timestamp for prepare and finish: the limiter must judge one attempt
    // against one clock reading, not two taken an Argon2 verify apart.
    let now = crate::unix_now();
    let attempt = {
        let mut guard = api
            .auth
            .write()
            .map_err(|_| Response::error(500, "auth state unavailable"))?;
        crate::auth::login_prepare(&mut guard, username, now, request.client_ip)
    };
    let proof = crate::auth::login_check(&attempt, password)
        .map_err(|_| Response::error(503, "sign-in is temporarily unavailable"))?;
    let mut guard = api
        .auth
        .write()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    let outcome = crate::auth::login_finish(&mut guard, attempt, proof, now);
    let signed_in = matches!(outcome, LoginOutcome::Session(_));
    drop(guard);
    if signed_in {
        persist(api);
    }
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

/// Create the account, then sign it in.
///
/// Creation and the session write are atomic; the expensive proof runs between
/// them with no lock held, so an admin signup cannot stall every request.
pub(crate) fn provision_and_sign_in(
    api: &Api,
    request: &Request,
    username: &str,
    password: &str,
    kind: Provision,
) -> Result<String, ProvisionError> {
    let now = crate::unix_now();
    with_auth_mut(api, |auth| {
        match kind {
            Provision::Owner => {
                if !auth.accounts.is_empty() {
                    return Err("setup is already complete".to_string());
                }
                auth.bootstrap_owner(username, password, now)?;
            }
            Provision::Viewer => {
                if !auth.allow_registration {
                    return Err("registration is closed".to_string());
                }
                let created = auth
                    .accounts
                    .register(username, password, Role::Viewer, now)
                    .map_err(|e| e.to_string())?
                    .username
                    .clone();
                auth.audit
                    .record(&created, "registered", Some(&created), None, now);
            }
        }
        Ok(())
    })
    .map_err(ProvisionError::Message)?;

    // `with_auth_mut` persisted the new account; a proof failure cannot erase it.

    let attempt = with_auth_mut(api, |auth| {
        Ok(crate::auth::login_prepare(
            auth,
            username,
            now,
            request.client_ip,
        ))
    })
    .map_err(|_| ProvisionError::State)?;

    let proof =
        crate::auth::login_check(&attempt, password).map_err(|_| ProvisionError::Unavailable)?;

    with_auth_mut(api, |auth| {
        match crate::auth::login_finish(auth, attempt, proof, now) {
            LoginOutcome::Session(id) => Ok(id),
            LoginOutcome::Rejected | LoginOutcome::Locked { .. } => {
                Err("account created but sign-in failed".to_string())
            }
        }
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

/// Revisions last written to disk, per component.
///
/// Without this every mutation rewrote all three state files: a sign-in rewrote
/// `accounts.json` and the whole audit log, and an audit entry rewrote the
/// sessions. Under concurrent requests that is the dominant cost of a login.
/// Write every state file whose contents changed since it was last stored.
///
/// Call only while holding at least the auth *read* lock: with no writer able to
/// run, a revision cannot advance between the comparison and the store. Prefer
/// [`persist`], which adds the serialiser and takes that lock for you.
fn persist_locked(api: &Api, auth: &crate::auth::AuthState) {
    let Ok(mut written) = api.written.lock() else {
        // A poisoned bookkeeping lock is not worth failing a request over: the
        // state in memory is authoritative, so store everything.
        eprintln!("platformd: state bookkeeping is poisoned; rewriting all state");
        let _ = auth.accounts.store(&api.accounts_path());
        let _ = auth.sessions.store(&api.sessions_path());
        let _ = auth.audit.store(&api.audit_path());
        return;
    };
    let accounts = auth.accounts.revision();
    if written.accounts != Some(accounts) {
        let path = api.accounts_path();
        match auth.accounts.store(&path) {
            Ok(()) => written.accounts = Some(accounts),
            Err(e) => eprintln!("platformd: cannot store accounts: {e}"),
        }
    }
    let sessions = auth.sessions.revision();
    if written.sessions != Some(sessions) {
        let path = api.sessions_path();
        match auth.sessions.store(&path) {
            Ok(()) => written.sessions = Some(sessions),
            Err(e) => eprintln!("platformd: cannot store sessions: {e}"),
        }
    }
    let audit = auth.audit.revision();
    if written.audit != Some(audit) {
        let path = api.audit_path();
        match auth.audit.store(&path) {
            Ok(()) => written.audit = Some(audit),
            Err(e) => eprintln!("platformd: cannot store audit log: {e}"),
        }
    }
}

/// Write what changed, without holding the auth lock across the file I/O.
///
/// The snapshot is taken under a read lock (so no writer can advance a revision
/// mid-write) and the whole call is serialised by `api.persist`, so two writers
/// cannot interleave their files.
pub fn persist(api: &Api) {
    let Ok(_serial) = api.persist.lock() else {
        eprintln!("platformd: persist serialiser is poisoned; not persisting");
        return;
    };
    match api.auth.read() {
        Ok(auth) => persist_locked(api, &auth),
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
    Response::html(crate::assets::auth())
}

pub(crate) fn session_cookie(id: &str, api: &Api) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        crate::context::SESSION_MAX_AGE_SECS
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
                // The matched bytes are ASCII, so char::from is lossless.
                out.push(char::from(byte));
            }
            other => {
                // Writing to a String cannot fail.
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}
