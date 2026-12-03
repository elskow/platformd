use crate::auth::LoginOutcome;
use crate::context::Api;
use crate::transport::{Request, Response};

use super::{
    auth_shell, authenticate, clear_cookie, persist, session, session_cookie, verify_csrf,
};

pub fn login_page(api: &Api, request: &Request) -> Response {
    if session(api, request).is_some() {
        return Response::redirect(&crate::handler::safe_next(request, "/"));
    }
    let empty = api.auth.read().is_ok_and(|auth| auth.accounts.is_empty());
    if empty {
        return Response::redirect("/auth/setup");
    }
    auth_shell(request)
}

pub fn login_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let next = crate::handler::safe_next(request, "/");

    let outcome = match authenticate(api, request, &username, &password) {
        Ok(outcome) => outcome,
        Err(response) => return response,
    };

    match outcome {
        LoginOutcome::Session(id) => {
            Response::redirect(&next).with_cookie(session_cookie(&id, api))
        }
        LoginOutcome::Locked { retry_after_secs } => super::render_error(
            "login",
            &next,
            &format!("Too many attempts. Try again in {retry_after_secs} seconds."),
        ),
        LoginOutcome::Rejected => {
            super::render_error("login", &next, "Invalid username or password.")
        }
    }
}

fn revoke(api: &Api, request: &Request) -> Result<(), Response> {
    let Some(current) = session(api, request) else {
        return Ok(());
    };
    verify_csrf(api, request, &current)?;
    let now = crate::unix_now();
    // A poisoned lock must not be reported as a successful sign-out: the session
    // would survive while the cookie says otherwise.
    let changed = {
        let mut auth = api
            .auth
            .write()
            .map_err(|_| Response::error(500, "auth state unavailable"))?;
        auth.logout(&current.id, now)
    };
    if changed {
        persist(api);
    }
    Ok(())
}

pub fn logout(api: &Api, request: &Request) -> Response {
    match revoke(api, request) {
        Ok(()) => Response::redirect("/auth/login").with_cookie(clear_cookie(api)),
        // A refused sign-out says so; silently redirecting home would look like success.
        Err(response) => response,
    }
}

pub fn logout_api(api: &Api, request: &Request) -> Response {
    if !request.same_origin() {
        return Response::error(403, "bad origin");
    }
    match revoke(api, request) {
        Ok(()) => Response::json(
            200,
            serde_json::json!({ "redirect": "/auth/login" }).to_string(),
        )
        .with_cookie(clear_cookie(api)),
        Err(response) => response,
    }
}
