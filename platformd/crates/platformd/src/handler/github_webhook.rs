use axum::{
    extract::{Request as HttpRequest, State},
    http::{HeaderMap, StatusCode},
    response::Response as HttpResponse,
};
use http_body_util::{BodyExt as _, Limited};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::context::Api;
use crate::handler::http::{collect_headers, error, into_http};
use crate::runtime::projects::webhook::{parse_event, valid_sha, verify_signature, Hook};
use crate::transport::Response;

const MAX_WEBHOOK_BYTES: usize = 1_048_576;

pub(crate) async fn webhook(
    State(api): State<Arc<Api>>,
    headers: HeaderMap,
    request: HttpRequest,
) -> HttpResponse {
    let body = match Limited::new(request.into_body(), MAX_WEBHOOK_BYTES)
        .collect()
        .await
    {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "webhook body too large"),
    };
    let headers = collect_headers(&headers);
    match tokio::task::spawn_blocking(move || handle_webhook(&api, &headers, &body)).await {
        Ok(response) => into_http(response),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "webhook handler panicked",
        ),
    }
}

fn handle_webhook(api: &Api, headers: &BTreeMap<String, String>, body: &[u8]) -> Response {
    let settings = match api.projects.settings() {
        Ok(Some(settings)) => settings,
        Ok(None) => return Response::error(503, "GitHub App is not configured"),
        Err(message) => return Response::error(500, &message),
    };
    let Some(secret) = settings
        .webhook_secret
        .as_deref()
        .filter(|value| !value.is_empty())
    else {
        return Response::error(503, "webhook secret is not configured");
    };
    let Some(event) = headers
        .get("x-github-event")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
    else {
        return Response::error(400, "missing X-GitHub-Event");
    };
    let Some(signature) = headers
        .get("x-hub-signature-256")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
    else {
        return Response::error(401, "invalid signature");
    };
    if !verify_signature(secret, body, signature) {
        return Response::error(401, "invalid signature");
    }
    if let Some(delivery) = headers
        .get("x-github-delivery")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
    {
        if !api.projects.accept_delivery(delivery) {
            return Response::json(
                200,
                serde_json::json!({ "ok": true, "duplicate": true }).to_string(),
            );
        }
    }
    let hook = match parse_event(event, body) {
        Ok(hook) => hook,
        Err(message) => return Response::error(400, &message),
    };
    match hook {
        Hook::Ping => Response::json(200, serde_json::json!({ "ok": true }).to_string()),
        Hook::Ignored(reason) => {
            Response::json(200, serde_json::json!({ "ignored": reason }).to_string())
        }
        Hook::Push {
            repo,
            branch,
            after,
            installation,
        } => handle_push(
            api,
            settings.installation_id,
            installation,
            &repo,
            &branch,
            &after,
        ),
    }
}

fn check_installation(configured: Option<u64>, incoming: Option<u64>) -> Result<(), Response> {
    let Some(expected) = configured else {
        return Err(Response::error(
            503,
            "GitHub App installation is not selected",
        ));
    };
    if incoming != Some(expected) {
        return Err(Response::error(403, "installation mismatch"));
    }
    Ok(())
}

fn handle_push(
    api: &Api,
    configured: Option<u64>,
    incoming: Option<u64>,
    repo: &str,
    branch: &str,
    after: &str,
) -> Response {
    if let Err(response) = check_installation(configured, incoming) {
        return response;
    }
    if !valid_sha(after) {
        return Response::error(400, "invalid commit sha");
    }
    if after.bytes().all(|byte| byte == b'0') {
        return Response::json(
            200,
            serde_json::json!({ "ignored": "branch deleted" }).to_string(),
        );
    }
    let matched = match api.projects.projects_for_repo_branch(repo, branch) {
        Ok(matched) => matched,
        Err(message) => return Response::error(500, &message),
    };
    if matched.is_empty() {
        return Response::json(
            200,
            serde_json::json!({ "ignored": "no project" }).to_string(),
        );
    }
    let mut accepted = Vec::with_capacity(matched.len());
    for name in matched {
        api.projects.request(name.as_str());
        accepted.push(name.to_string());
    }
    Response::json(200, serde_json::json!({ "accepted": accepted }).to_string())
}
