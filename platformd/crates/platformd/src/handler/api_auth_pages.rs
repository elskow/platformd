use crate::auth::LoginOutcome;
use crate::context::Api;
use crate::handler::auth::authenticate;
use crate::handler::auth::{provision_and_sign_in, session_cookie, signed_in, Provision};
use crate::handler::http::RequestView;
use crate::transport::{Request, Response};
use serde::Deserialize;

pub(crate) fn mode(api: &Api, request: &RequestView<'_>) -> Response {
    let next = crate::handler::safe_next(request, "/");
    if signed_in(api, request) {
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

pub(crate) fn login(api: &Api, request: &Request) -> Response {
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
            LoginOutcome::Rejected => {
                Response::error(401, &outcome.refusal_message().unwrap_or_default())
            }
            LoginOutcome::Locked { retry_after_secs } => Response::json(
                429,
                serde_json::json!({
                    "error": outcome.refusal_message().unwrap_or_default(),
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

fn provision_json(
    api: &Api,
    request: &Request,
    body: &CredentialsBody,
    kind: Provision,
    preclaim: Option<Response>,
) -> Response {
    if body.password != body.confirm {
        return Response::error(400, "The two passwords do not match.");
    }
    if let Some(response) = preclaim {
        return response;
    }
    let next = crate::handler::safe_next(request, "/");
    match provision_and_sign_in(api, request, &body.username, &body.password, kind) {
        Ok(id) => Response::json(200, serde_json::json!({ "redirect": next }).to_string())
            .with_cookie(session_cookie(&id, api)),
        Err(error) => Response::error(error.status(), error.message()),
    }
}

pub(crate) fn setup(api: &Api, request: &Request) -> Response {
    origin_checked(request, || {
        let body: CredentialsBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let claimed = api.auth.read().is_ok_and(|auth| !auth.accounts.is_empty());
        provision_json(
            api,
            request,
            &body,
            Provision::Owner,
            claimed.then(|| {
                Response::json(
                    200,
                    serde_json::json!({ "redirect": "/auth/login" }).to_string(),
                )
            }),
        )
    })
}

pub(crate) fn register(api: &Api, request: &Request) -> Response {
    origin_checked(request, || {
        let body: CredentialsBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        provision_json(api, request, &body, Provision::Viewer, None)
    })
}
