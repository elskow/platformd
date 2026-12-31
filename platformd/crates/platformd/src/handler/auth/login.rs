use crate::auth::LoginOutcome;
use crate::context::Api;
use crate::transport::{Request, RequestInfo, Response};

use super::{
    auth_shell, authenticate, clear_cookie, persist, session, session_cookie, signed_in,
    verify_csrf,
};

pub fn login_page(api: &Api, request: &impl RequestInfo) -> Response {
    if signed_in(api, request) {
        return Response::redirect(&crate::handler::safe_next(request, "/"));
    }
    let empty = api.auth.read().is_ok_and(|auth| auth.accounts.is_empty());
    if empty {
        return Response::redirect("/auth/setup");
    }
    auth_shell(request)
}

pub fn login_submit(api: &Api, request: &Request) -> Response {
    if !request.same_origin() {
        return Response::error(403, "bad origin");
    }
    let form = request.form_map();
    let username = form.get("username").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    let next = crate::handler::safe_next(request, "/");

    let outcome = match authenticate(api, request, &username, &password) {
        Ok(outcome) => outcome,
        Err(response) => return response,
    };

    if let LoginOutcome::Session(id) = outcome {
        Response::redirect(&next).with_cookie(session_cookie(&id, api))
    } else {
        let message = outcome.refusal_message().unwrap_or_default();
        super::render_error("login", &next, &message)
    }
}

fn revoke(api: &Api, request: &Request) -> Result<(), Response> {
    let Some(current) = session(api, request) else {
        return Ok(());
    };
    verify_csrf(api, request, &current)?;
    let now = crate::unix_now();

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
