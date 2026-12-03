use crate::auth::LoginOutcome;
use crate::context::Api;
use crate::handler::auth::authenticate;
use crate::handler::auth::{provision_and_sign_in, session_cookie, Provision, ProvisionError};
use crate::handler::session;
use crate::transport::{Request, Response};
use serde::Deserialize;

pub(crate) fn mode(request: &Request, api: &Api) -> Response {
    let next = crate::handler::safe_next(request, "/");
    if session(api, request).is_some() {
        return Response::json(200, serde_json::json!({ "redirect": "/" }).to_string());
    }
    let Ok(auth) = api.auth.read() else {
        return Response::error(500, "auth state unavailable");
    };
    if auth.accounts.is_empty() {
        return Response::json(
            200,
            serde_json::json!({ "mode": "setup", "next": next }).to_string(),
        );
    }
    if !auth.allow_registration {
        return Response::json(
            200,
            serde_json::json!({ "mode": "login", "next": next }).to_string(),
        );
    }
    Response::json(
        200,
        serde_json::json!({ "mode": "login", "next": next, "register": true }).to_string(),
    )
}

fn origin_checked(request: &Request, body: impl FnOnce() -> Response) -> Response {
    if !request.same_origin() {
        return Response::error(403, "bad origin");
    }
    body()
}

#[derive(Deserialize)]
struct LoginBody {
    username: String,
    password: String,
}

pub(crate) fn login(request: &Request, api: &Api) -> Response {
    origin_checked(request, || {
        let body: LoginBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let next = crate::handler::safe_next(request, "/");
        let outcome = match authenticate(api, request, &body.username, &body.password) {
            Ok(outcome) => outcome,
            Err(response) => return response,
        };
        match outcome {
            LoginOutcome::Session(id) => {
                Response::json(200, serde_json::json!({ "redirect": next }).to_string())
                    .with_cookie(session_cookie(&id, api))
            }
            LoginOutcome::Rejected => Response::error(401, "Invalid username or password."),
            LoginOutcome::Locked { retry_after_secs } => Response::json(
                429,
                serde_json::json!({
                    "error": format!("Too many attempts. Try again in {retry_after_secs} seconds."),
                    "retry_after": retry_after_secs,
                })
                .to_string(),
            ),
        }
    })
}

#[derive(Deserialize)]
struct CredentialsBody {
    username: String,
    password: String,
    confirm: String,
}

pub(crate) fn setup(request: &Request, api: &Api) -> Response {
    origin_checked(request, || {
        let body: CredentialsBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        if body.password != body.confirm {
            return Response::error(400, "The two passwords do not match.");
        }
        let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
        if claimed {
            return Response::json(
                200,
                serde_json::json!({ "redirect": "/auth/login" }).to_string(),
            );
        }
        let next = crate::handler::safe_next(request, "/");
        match provision_and_sign_in(
            api,
            request,
            &body.username,
            &body.password,
            Provision::Owner,
        ) {
            Ok(id) => Response::json(200, serde_json::json!({ "redirect": next }).to_string())
                .with_cookie(session_cookie(&id, api)),
            Err(ProvisionError::Message(message)) => Response::error(400, &message),
            Err(ProvisionError::Unavailable) => {
                Response::error(503, "sign-in is temporarily unavailable")
            }
            Err(ProvisionError::State) => Response::error(500, "auth state unavailable"),
        }
    })
}

pub(crate) fn register(request: &Request, api: &Api) -> Response {
    origin_checked(request, || {
        let body: CredentialsBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        if body.password != body.confirm {
            return Response::error(400, "The two passwords do not match.");
        }
        let next = crate::handler::safe_next(request, "/");
        match provision_and_sign_in(
            api,
            request,
            &body.username,
            &body.password,
            Provision::Viewer,
        ) {
            Ok(id) => Response::json(200, serde_json::json!({ "redirect": next }).to_string())
                .with_cookie(session_cookie(&id, api)),
            Err(ProvisionError::Message(message)) => Response::error(400, &message),
            Err(ProvisionError::Unavailable) => {
                Response::error(503, "sign-in is temporarily unavailable")
            }
            Err(ProvisionError::State) => Response::error(500, "auth state unavailable"),
        }
    })
}
