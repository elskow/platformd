use crate::context::Api;
use crate::transport::{Request, RequestInfo, Response};

use super::{auth_shell, provision_and_sign_in, session_cookie, Provision, ProvisionError};

fn local_only(request: &Request) -> bool {
    request.client_ip.is_some_and(|ip| ip.is_loopback())
}

pub fn setup_page(api: &Api, request: &Request) -> Response {
    let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
    if claimed {
        return Response::redirect("/auth/login");
    }
    if !local_only(request) {
        return Response::error(403, "Setup is only available from the local host.");
    }
    auth_shell(request)
}

pub fn setup_submit(api: &Api, request: &Request) -> Response {
    let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
    if claimed {
        return Response::redirect("/auth/login");
    }
    if !local_only(request) {
        return Response::error(403, "Setup is only available from the local host.");
    }
    provision_form(api, request, "setup", Provision::Owner)
}

pub fn register_page(api: &Api, request: &impl RequestInfo) -> Response {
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
    provision_form(api, request, "register", Provision::Viewer)
}

fn provision_form(api: &Api, request: &Request, screen: &'static str, kind: Provision) -> Response {
    if !request.same_origin() {
        return Response::error(403, "bad origin");
    }
    let form = request.form_map();
    let username = form.get("username").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    let confirm = form.get("confirm").cloned().unwrap_or_default();
    let next = crate::handler::safe_next(request, "/");

    if password != confirm {
        return super::render_error(screen, &next, "The two passwords do not match.");
    }
    match provision_and_sign_in(api, request, &username, &password, kind) {
        Ok(session_id) => Response::redirect(&next).with_cookie(session_cookie(&session_id, api)),
        Err(ProvisionError::Message(message)) => super::render_error(screen, &next, &message),
        Err(error) => Response::error(error.status(), error.message()),
    }
}
