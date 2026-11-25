use crate::api::auth_pages::AuthForm;
use crate::api::dashboard::Nav;
use crate::api::pages::AccountPage;
use crate::api::Api;
use crate::auth::account::Role;
use crate::auth::password;
use crate::auth::LoginOutcome;
use crate::http::server::{Request, Response};
use askama::Template;

pub const SESSION_COOKIE: &str = "platformd_session";

pub struct Session {
    pub id: String,
    pub account: crate::auth::Account,
    pub csrf: String,
}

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

pub fn login_page(api: &Api, request: &Request) -> Response {
    if session(api, request).is_some() {
        return Response::redirect(&safe_next(request));
    }
    with_auth(api, |auth| {
        if auth.accounts.is_empty() {
            return Response::redirect("/auth/setup");
        }
        render(AuthForm::login(
            safe_next(request),
            None,
            auth.allow_registration,
        ))
    })
}

pub fn setup_page(api: &Api, request: &Request) -> Response {
    with_auth(api, |auth| {
        if !auth.accounts.is_empty() {
            return Response::redirect("/auth/login");
        }
        render(AuthForm::setup(safe_next(request), None))
    })
}

pub fn setup_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = safe_next(request);

    if password != confirm {
        return render(AuthForm::setup(
            next,
            Some("The two passwords do not match.".into()),
        ));
    }

    let claimed = api
        .auth
        .lock()
        .map(|auth| !auth.accounts.is_empty())
        .unwrap_or(false);
    if claimed {
        return Response::redirect("/auth/login");
    }

    let outcome = with_auth_mut(api, |auth| {
        auth.bootstrap_owner(&username, &password, crate::unix_now())?;
        match auth.login(&username, &password, crate::unix_now()) {
            LoginOutcome::Session(id) => Ok(id),
            LoginOutcome::Rejected | LoginOutcome::Locked { .. } => {
                Err("account created but sign-in failed".to_string())
            }
        }
    });

    match outcome {
        Ok(session_id) => {
            Response::redirect(&next).with_cookie(session_cookie(&session_id, api.secure_cookies))
        }
        Err(message) => render(AuthForm::setup(next, Some(message))),
    }
}

pub fn register_page(api: &Api, request: &Request) -> Response {
    with_auth(api, |auth| {
        if !auth.allow_registration {
            return Response::html_error(
                403,
                "Registration is closed.",
                "Ask an owner to create an account for you.",
            );
        }
        render(AuthForm::register(safe_next(request), None))
    })
}

pub fn login_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let next = safe_next(request);

    let outcome = {
        let mut guard = match api.auth.lock() {
            Ok(guard) => guard,
            Err(_) => return Response::error(500, "auth state unavailable"),
        };
        let outcome = guard.login(&username, &password, crate::unix_now());
        if matches!(outcome, LoginOutcome::Session(_)) {
            persist_locked(api, &guard);
        }
        outcome
    };

    match outcome {
        LoginOutcome::Session(id) => {
            Response::redirect(&next).with_cookie(session_cookie(&id, api.secure_cookies))
        }
        LoginOutcome::Locked { retry_after_secs } => render(AuthForm::login(
            next,
            Some(format!(
                "Too many attempts. Try again in {} seconds.",
                retry_after_secs
            )),
            false,
        )),
        LoginOutcome::Rejected => render(AuthForm::login(
            next,
            Some("Invalid username or password.".into()),
            false,
        )),
    }
}

pub fn register_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = safe_next(request);

    if password != confirm {
        return render(AuthForm::register(
            next,
            Some("The two passwords do not match.".into()),
        ));
    }

    let outcome = with_auth_mut(api, |auth| {
        if !auth.allow_registration {
            return Err("registration is closed".to_string());
        }
        let created = auth
            .accounts
            .register(&username, &password, Role::Viewer, crate::unix_now())
            .map_err(|e| e.to_string())?
            .username
            .clone();
        auth.audit.record(
            &created,
            "registered",
            Some(&created),
            None,
            crate::unix_now(),
        );
        match auth.login(&username, &password, crate::unix_now()) {
            LoginOutcome::Session(id) => Ok(id),
            _ => Err("account created but sign-in failed".to_string()),
        }
    });

    match outcome {
        Ok(session_id) => {
            Response::redirect(&next).with_cookie(session_cookie(&session_id, api.secure_cookies))
        }
        Err(message) => render(AuthForm::register(next, Some(message))),
    }
}

pub fn logout(api: &Api, request: &Request) -> Response {
    let current = session(api, request);
    if let Some(current) = &current {
        if verify_csrf(api, request, current).is_err() {
            return Response::redirect("/");
        }
    }
    if let Some(current) = current {
        if let Ok(mut auth) = api.auth.lock() {
            let now = crate::unix_now();
            auth.logout(&current.id, now);
            auth.forget_session(&current.id, now);
        }
        persist(api);
    }
    Response::redirect("/auth/login").with_cookie(clear_cookie(api.secure_cookies))
}

pub fn account_page(api: &Api, request: &Request) -> Response {
    let current = match require_page(api, request, Role::Viewer) {
        Ok(session) => session,
        Err(response) => return response,
    };
    render_account(api, &current, None, None)
}

pub fn account_password(api: &Api, request: &Request) -> Response {
    let current = match require_page(api, request, Role::Viewer) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &current) {
        return response;
    }

    let current_password = request.form("current").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();

    if password != confirm {
        return render_account(
            api,
            &current,
            None,
            Some("The two passwords do not match.".into()),
        );
    }
    if let Err(e) =
        crate::auth::account::validate_password(&password, crate::auth::accounts::MIN_PASSWORD_LEN)
    {
        return render_account(api, &current, None, Some(e.to_string()));
    }
    if !password::verify(&current_password, &current.account.password_hash) {
        return render_account(
            api,
            &current,
            None,
            Some("Current password is wrong.".into()),
        );
    }

    let outcome = with_auth_mut(api, |auth| {
        auth.accounts
            .set_password(&current.account.username, &password)
            .map_err(|e| e.to_string())?;
        auth.sessions.remove_user(&current.account.username);
        auth.audit.record(
            &current.account.username,
            "changed their password",
            None,
            Some("all sessions were signed out"),
            crate::unix_now(),
        );
        Ok(())
    });

    match outcome {
        Ok(()) => Response::redirect("/auth/login").with_cookie(clear_cookie(api.secure_cookies)),
        Err(message) => render_account(api, &current, None, Some(message)),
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

fn render_account(
    _api: &Api,
    current: &Session,
    notice: Option<String>,
    error: Option<String>,
) -> Response {
    let page = AccountPage::build(nav_for(current, "account"), &current.account, notice, error);
    match page.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::error(500, &e.to_string()),
    }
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

fn render(form: AuthForm) -> Response {
    use askama::Template as _;
    match form.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::error(500, &e.to_string()),
    }
}

fn session_cookie(id: &str, secure: bool) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        crate::api::SESSION_MAX_AGE_SECS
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
    if raw.starts_with('/') && !raw.starts_with("//") && !raw.contains('\\') {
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
