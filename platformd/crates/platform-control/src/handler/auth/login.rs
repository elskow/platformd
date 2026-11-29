use super::*;

pub fn login_page(api: &Api, request: &Request) -> Response {
    if session(api, request).is_some() {
        return Response::redirect(&safe_next(request));
    }
    with_auth(api, |auth| {
        if auth.accounts.is_empty() {
            return Response::redirect("/auth/setup");
        }
        let form = if auth.allow_registration {
            AuthForm::login_offering_register(safe_next(request), None)
        } else {
            AuthForm::login(safe_next(request), None)
        };
        render(&form)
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
        let outcome = guard.login_from(&username, &password, crate::unix_now(), request.client_ip);
        if matches!(outcome, LoginOutcome::Session(_)) {
            persist_locked(api, &guard);
        }
        outcome
    };

    match outcome {
        LoginOutcome::Session(id) => {
            Response::redirect(&next).with_cookie(session_cookie(&id, api.secure_cookies))
        }
        LoginOutcome::Locked { retry_after_secs } => render(&AuthForm::login(
            next,
            Some(format!(
                "Too many attempts. Try again in {} seconds.",
                retry_after_secs
            )),
        )),
        LoginOutcome::Rejected => render(&AuthForm::login(
            next,
            Some("Invalid username or password.".into()),
        )),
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
