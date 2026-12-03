use crate::auth::account::Role;
use crate::auth::{login_check, login_finish, login_prepare, LoginOutcome};
use crate::context::Api;
use crate::transport::{Request, Response};

use super::{auth_shell, session_cookie, with_auth_mut};

pub fn setup_page(api: &Api, request: &Request) -> Response {
    let _ = request;
    let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
    if claimed {
        return Response::redirect("/auth/login");
    }
    auth_shell(request)
}

pub fn setup_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = crate::handler::safe_next(request, "/");

    if password != confirm {
        return super::render_error("setup", &next, "The two passwords do not match.");
    }

    let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
    if claimed {
        return Response::redirect("/auth/login");
    }

    let outcome = with_auth_mut(api, |auth| {
        auth.bootstrap_owner(&username, &password, crate::unix_now())?;
        let attempt = login_prepare(auth, &username, crate::unix_now(), request.client_ip);
        let proof = login_check(&attempt, &password);
        match login_finish(auth, attempt, proof, crate::unix_now()) {
            LoginOutcome::Session(id) => Ok(id),
            LoginOutcome::Rejected | LoginOutcome::Locked { .. } => {
                Err("account created but sign-in failed".to_string())
            }
        }
    });

    match outcome {
        Ok(session_id) => Response::redirect(&next).with_cookie(session_cookie(&session_id, api)),
        Err(message) => super::render_error("setup", &next, &message),
    }
}

pub fn register_page(api: &Api, request: &Request) -> Response {
    let closed = api
        .auth
        .read()
        .map_or(true, |auth| !auth.allow_registration);
    if closed {
        return Response::error(
            403,
            "Registration is closed. Ask an owner to create an account for you.",
        );
    }
    auth_shell(request)
}

pub fn register_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = crate::handler::safe_next(request, "/");

    if password != confirm {
        return super::render_error("register", &next, "The two passwords do not match.");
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
        let attempt = login_prepare(auth, &username, crate::unix_now(), request.client_ip);
        let proof = login_check(&attempt, &password);
        match login_finish(auth, attempt, proof, crate::unix_now()) {
            LoginOutcome::Session(id) => Ok(id),
            _ => Err("account created but sign-in failed".to_string()),
        }
    });

    match outcome {
        Ok(session_id) => Response::redirect(&next).with_cookie(session_cookie(&session_id, api)),
        Err(message) => super::render_error("register", &next, &message),
    }
}
