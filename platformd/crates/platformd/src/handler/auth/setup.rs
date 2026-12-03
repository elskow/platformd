use crate::context::Api;
use crate::transport::{Request, Response};

use super::{auth_shell, provision_and_sign_in, session_cookie, Provision, ProvisionError};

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

    match provision_and_sign_in(api, request, &username, &password, Provision::Owner) {
        Ok(session_id) => Response::redirect(&next).with_cookie(session_cookie(&session_id, api)),
        Err(ProvisionError::Message(message)) => super::render_error("setup", &next, &message),
        Err(ProvisionError::Unavailable) => {
            Response::error(503, "sign-in is temporarily unavailable")
        }
        Err(ProvisionError::State) => Response::error(500, "auth state unavailable"),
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

    match provision_and_sign_in(api, request, &username, &password, Provision::Viewer) {
        Ok(session_id) => Response::redirect(&next).with_cookie(session_cookie(&session_id, api)),
        Err(ProvisionError::Message(message)) => super::render_error("register", &next, &message),
        Err(ProvisionError::Unavailable) => {
            Response::error(503, "sign-in is temporarily unavailable")
        }
        Err(ProvisionError::State) => Response::error(500, "auth state unavailable"),
    }
}
