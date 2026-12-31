pub(crate) use crate::auth::account::Role;
use crate::auth::LoginOutcome;
use crate::context::{Api, Session, SessionAccount};
use crate::transport::{Request, RequestInfo, Response};

mod login;
pub use login::*;
mod setup;
pub use setup::*;
mod access;
pub use access::signed_in;
pub(crate) use access::{require_api_read, require_api_role, require_page_access, root_access};
mod forbidden;
mod session_view;
pub(crate) use session_view::with_session_view;

pub const SESSION_COOKIE: &str = "platformd_session";

enum Lookup {
    Found(Session),
    NeedsCsrf { id: String, account: SessionAccount },
    None,
}

pub(super) fn request_account<'a, 'b, R: RequestInfo + ?Sized>(
    guard: &'b crate::auth::AuthState,
    request: &'a R,
    now: u64,
) -> Option<(&'b crate::auth::Account, &'a str)> {
    let id = request.cookie_value(SESSION_COOKIE)?;
    let account = guard.account_for(id, now)?;
    (!account.disabled).then_some((account, id))
}

fn lookup_session<R: RequestInfo + ?Sized>(
    guard: &crate::auth::AuthState,
    request: &R,
    now: u64,
) -> Lookup {
    let Some((account, id)) = request_account(guard, request, now) else {
        return Lookup::None;
    };
    let id = id.to_string();
    let account = SessionAccount::from_account(account);
    match guard.csrf_for(&id, now) {
        Some(csrf) => Lookup::Found(Session { id, account, csrf }),
        None => Lookup::NeedsCsrf { id, account },
    }
}

fn finish_session(api: &Api, lookup: Lookup, now: u64) -> Option<Session> {
    match lookup {
        Lookup::Found(session) => Some(session),
        Lookup::NeedsCsrf { id, account } => {
            let csrf = api.auth.write().ok()?.issue_csrf(&id, now);
            Some(Session { id, account, csrf })
        }
        Lookup::None => None,
    }
}

fn csrf_token(request: &Request) -> Option<std::borrow::Cow<'_, str>> {
    request
        .header("x-csrf-token")
        .map(std::borrow::Cow::Borrowed)
        .or_else(|| request.form("csrf").map(std::borrow::Cow::Owned))
}

pub fn session(api: &Api, request: &Request) -> Option<Session> {
    let now = crate::unix_now();
    let lookup = {
        let guard = api.auth.read().ok()?;
        lookup_session(&guard, request, now)
    };
    finish_session(api, lookup, now)
}

pub fn verify_csrf(api: &Api, request: &Request, session: &Session) -> Result<(), Response> {
    let Some(token) = csrf_token(request) else {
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
    let now = crate::unix_now();
    let guard = api
        .auth
        .read()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    if guard.accounts.is_empty() {
        return Err(Response::redirect("/auth/setup"));
    }
    let Some((account, id)) = request_account(&guard, request, now) else {
        return Err(login_redirect(request));
    };
    if account.role < needed {
        return Err(if request.method == "GET" {
            forbidden::page(account.role, &account.username, needed)
        } else {
            Response::error(
                403,
                "You do not have access to that. This page needs a higher role.",
            )
        });
    }
    let Some(token) = csrf_token(request) else {
        return Err(csrf_missing(request));
    };
    if !guard.csrf_valid(&token, id, now) {
        return Err(csrf_expired(request));
    }
    Ok(Session {
        id: id.to_string(),
        account: SessionAccount::from_account(account),
        csrf: token.into_owned(),
    })
}

pub(super) fn login_redirect(request: &impl RequestInfo) -> Response {
    Response::redirect(&format!(
        "/auth/login?next={}",
        url_encode(request.path_str())
    ))
}

pub fn require_page(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    let now = crate::unix_now();
    let lookup = {
        let guard = api
            .auth
            .read()
            .map_err(|_| Response::error(500, "auth state unavailable"))?;
        if guard.accounts.is_empty() {
            return Err(Response::redirect("/auth/setup"));
        }
        lookup_session(&guard, request, now)
    };
    match finish_session(api, lookup, now) {
        Some(current) if current.account.role >= needed => Ok(current),
        Some(current) if request.method == "GET" => Err(forbidden::page(
            current.account.role,
            &current.account.username,
            needed,
        )),
        Some(_) => Err(Response::error(
            403,
            "You do not have access to that. This page needs a higher role.",
        )),
        None => Err(login_redirect(request)),
    }
}

pub fn require_api(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    authorize_api(api, request, needed, ApiAccess::Read)
}

pub fn require_api_write(api: &Api, request: &Request, needed: Role) -> Result<Session, Response> {
    authorize_api(api, request, needed, ApiAccess::Write)
}

#[derive(Clone, Copy)]
enum ApiAccess {
    Read,
    Write,
}

fn authorize_api(
    api: &Api,
    request: &Request,
    needed: Role,
    access: ApiAccess,
) -> Result<Session, Response> {
    let write = matches!(access, ApiAccess::Write);
    let now = crate::unix_now();
    let lookup = {
        let guard = api
            .auth
            .read()
            .map_err(|_| Response::error(500, "auth state unavailable"))?;
        if guard.accounts.is_empty() {
            return Err(Response::error(
                401,
                "no owner exists yet; finish /auth/setup",
            ));
        }
        let lookup = lookup_session(&guard, request, now);
        if write && request.method != "GET" {
            if let Lookup::Found(current) = &lookup {
                if current.account.role < needed {
                    return Err(Response::error(403, "insufficient role"));
                }
                return match csrf_token(request) {
                    None => Err(csrf_missing(request)),
                    Some(token) if guard.csrf_valid(&token, &current.id, now) => {
                        Ok(current.clone())
                    }
                    Some(_) => Err(csrf_expired(request)),
                };
            }
        }
        lookup
    };
    let current =
        finish_session(api, lookup, now).ok_or_else(|| Response::error(401, "sign in required"))?;
    if current.account.role < needed {
        return Err(Response::error(403, "insufficient role"));
    }
    if write && request.method != "GET" {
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

fn auth_shell(request: &impl RequestInfo) -> Response {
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
