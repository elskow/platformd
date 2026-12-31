use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::apps::audit_record;
use crate::handler::http::{api_bridge, route};
use crate::runtime::projects::{Github, GithubError, GithubSettings};
use crate::transport::{Request, Response};
use axum::extract::{Request as HttpRequest, State};
use axum::routing::{get, post, put};
use axum::Router;
use platform_domain::RepoSlug;
use std::sync::Arc;

const CONFIGURE: &str = "the GitHub App is not configured; set it up under /admin/github first";

#[derive(serde::Deserialize)]
struct SettingsBody {
    app_id: u64,
    slug: String,
    #[serde(default)]
    private_key: String,
    #[serde(default)]
    webhook_secret: String,
}

#[derive(serde::Deserialize)]
struct InstallationBody {
    installation_id: u64,
}

pub(crate) fn router(router: Router<Arc<Api>>) -> Router<Arc<Api>> {
    let router = route!(router, get, "/api/github/settings", settings_get);
    let router = route!(router, put, "/api/github/settings", settings_put);
    let router = route!(router, get, "/api/github/status", status_get);
    let router = route!(router, get, "/api/github/installations", installations_get);
    let router = route!(router, put, "/api/github/installation", installation_put);
    let router = route!(router, get, "/api/github/repos", repos_get);
    let router = route!(router, get, "/api/github/branches", branches_get);
    router.route(
        "/api/github/webhook",
        post(crate::handler::github_webhook::webhook),
    )
}

fn webhook_url(api: &Api) -> Option<String> {
    api.config()
        .api
        .public_url
        .clone()
        .map(|base| format!("{base}/api/github/webhook"))
}

fn has_webhook_secret(settings: &GithubSettings) -> bool {
    settings
        .webhook_secret
        .as_deref()
        .is_some_and(|secret| !secret.is_empty())
}

fn status_get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, _| {
        let url = webhook_url(api);
        match api.projects.settings() {
            Ok(Some(settings)) => Response::json(
                200,
                serde_json::json!({
                    "configured": true,
                    "has_installation": settings.installation_id.is_some(),
                    "installation_id": settings.installation_id,
                    "install_url": Github::install_url(&settings),
                    "has_webhook_secret": has_webhook_secret(&settings),
                    "webhook_url": url,
                })
                .to_string(),
            ),
            Ok(None) => Response::json(
                200,
                serde_json::json!({
                    "configured": false,
                    "has_installation": false,
                    "installation_id": null,
                    "install_url": null,
                    "has_webhook_secret": false,
                    "webhook_url": url,
                })
                .to_string(),
            ),
            Err(message) => Response::error(500, &message),
        }
    })
}

fn settings_get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, _| {
        let url = webhook_url(api);
        match api.projects.settings() {
            Ok(Some(settings)) => Response::json(
                200,
                serde_json::json!({
                    "configured": true,
                    "app_id": settings.app_id,
                    "slug": settings.slug,
                    "installation_id": settings.installation_id,
                    "install_url": Github::install_url(&settings),
                    "has_webhook_secret": has_webhook_secret(&settings),
                    "webhook_url": url,
                })
                .to_string(),
            ),
            Ok(None) => Response::json(
                200,
                serde_json::json!({
                    "configured": false,
                    "app_id": null,
                    "slug": null,
                    "installation_id": null,
                    "install_url": null,
                    "has_webhook_secret": false,
                    "webhook_url": url,
                })
                .to_string(),
            ),
            Err(message) => Response::error(500, &message),
        }
    })
}

fn settings_put(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, current| {
        let body: SettingsBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let slug = body.slug.trim().to_string();
        let valid_slug = !slug.is_empty()
            && slug
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
        if !valid_slug {
            let fields = std::collections::BTreeMap::from([(
                "slug".to_string(),
                "invalid slug".to_string(),
            )]);
            return Response::error_with_fields(400, "The app slug is invalid.", &fields);
        }
        let existing = match api.projects.settings() {
            Ok(existing) => existing,
            Err(message) => return Response::error(500, &message),
        };
        let key_pem = if body.private_key.trim().is_empty() {
            if let Some(prev) = existing.as_ref() {
                prev.private_key_pem.clone()
            } else {
                let message = "The private key is required.".to_string();
                let fields = std::collections::BTreeMap::from([(
                    "private_key".to_string(),
                    message.clone(),
                )]);
                return Response::error_with_fields(400, &message, &fields);
            }
        } else {
            if let Err(error) = jsonwebtoken::EncodingKey::from_rsa_pem(body.private_key.as_bytes())
            {
                let message = format!("The private key is not a PKCS#1 RSA key: {error}");
                let fields = std::collections::BTreeMap::from([(
                    "private_key".to_string(),
                    message.clone(),
                )]);
                return Response::error_with_fields(400, &message, &fields);
            }
            body.private_key
        };
        let trimmed_secret = body.webhook_secret.trim();
        let webhook_secret = if trimmed_secret.is_empty() {
            existing
                .as_ref()
                .and_then(|prev| prev.webhook_secret.clone())
        } else {
            let valid = (8..=256).contains(&trimmed_secret.len())
                && !trimmed_secret
                    .bytes()
                    .any(|byte| byte < 0x20 || byte == 0x7f);
            if !valid {
                return Response::error(400, "webhook secret must be 8-256 printable bytes");
            }
            Some(trimmed_secret.to_string())
        };
        let installation_id = existing.and_then(|settings| {
            (settings.app_id == body.app_id)
                .then_some(settings.installation_id)
                .flatten()
        });
        let settings = GithubSettings {
            app_id: body.app_id,
            slug,
            private_key_pem: key_pem,
            installation_id,
            webhook_secret,
        };
        if let Err(message) = api.projects.save_settings(&settings) {
            return Response::error(500, &message);
        }
        audit_record(
            api,
            &current.account.username,
            "configured github app",
            &settings.slug,
            Some(&settings.app_id.to_string()),
        );
        Response::json(
            200,
            serde_json::json!({
                "saved": true,
                "has_webhook_secret": has_webhook_secret(&settings),
                "webhook_url": webhook_url(api),
            })
            .to_string(),
        )
    })
}

fn installations_get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, _| {
        let settings = match load(api) {
            Ok(settings) => settings,
            Err(response) => return response,
        };
        match api.projects.github().installations(&settings) {
            Ok(rows) => {
                let rows: Vec<_> = rows
                    .iter()
                    .map(|row| serde_json::json!({ "id": row.id, "account": row.account }))
                    .collect();
                Response::json(
                    200,
                    serde_json::json!({ "installations": rows }).to_string(),
                )
            }
            Err(error) => github_error(&error),
        }
    })
}

fn installation_put(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, current| {
        let body: InstallationBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        let settings = match load(api) {
            Ok(settings) => settings,
            Err(response) => return response,
        };
        let rows = match api.projects.github().installations(&settings) {
            Ok(rows) => rows,
            Err(error) => return github_error(&error),
        };
        if !rows.iter().any(|row| row.id == body.installation_id) {
            return Response::error(
                400,
                &format!(
                    "installation {} is not available to this app",
                    body.installation_id
                ),
            );
        }
        let settings = GithubSettings {
            installation_id: Some(body.installation_id),
            ..settings
        };
        if let Err(message) = api.projects.save_settings(&settings) {
            return Response::error(500, &message);
        }
        audit_record(
            api,
            &current.account.username,
            "set github installation",
            &body.installation_id.to_string(),
            None,
        );
        Response::json(200, serde_json::json!({ "saved": true }).to_string())
    })
}

fn repos_get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let settings = match load(api) {
            Ok(settings) => settings,
            Err(response) => return response,
        };
        let installation = match authorized_installation(request, current, &settings) {
            Ok(installation) => installation,
            Err(response) => return response,
        };
        match api.projects.github().repos(&settings, installation) {
            Ok(rows) => {
                let rows: Vec<_> = rows
                    .iter()
                    .map(|row| {
                        serde_json::json!({
                            "full_name": row.full_name,
                            "default_branch": row.default_branch,
                        })
                    })
                    .collect();
                Response::json(200, serde_json::json!({ "repos": rows }).to_string())
            }
            Err(error) => github_error(&error),
        }
    })
}

fn branches_get(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, current| {
        let settings = match load(api) {
            Ok(settings) => settings,
            Err(response) => return response,
        };
        let installation = match authorized_installation(request, current, &settings) {
            Ok(installation) => installation,
            Err(response) => return response,
        };
        let repo = match request.query_value("repo") {
            Some(repo) => match RepoSlug::new(repo.to_string()) {
                Ok(repo) => repo,
                Err(error) => return Response::error(400, &error.to_string()),
            },
            None => return Response::error(400, "repo is required"),
        };
        match api
            .projects
            .github()
            .branches(&settings, installation, repo.as_str())
        {
            Ok(rows) => Response::json(200, serde_json::json!({ "branches": rows }).to_string()),
            Err(error) => github_error(&error),
        }
    })
}

fn load(api: &Api) -> Result<GithubSettings, Response> {
    match api.projects.settings() {
        Ok(Some(settings)) => Ok(settings),
        Ok(None) => Err(Response::error(400, CONFIGURE)),
        Err(message) => Err(Response::error(500, &message)),
    }
}

fn authorized_installation(
    request: &Request,
    actor: &crate::context::Session,
    settings: &GithubSettings,
) -> Result<u64, Response> {
    let requested = match request.query_value("installation_id") {
        Some(raw) => raw
            .parse::<u64>()
            .map_err(|_| Response::error(400, "installation_id must be a number"))?,
        None => {
            return settings
                .installation_id
                .ok_or_else(|| Response::error(400, "no GitHub installation is connected yet"));
        }
    };
    if actor.account.role < Role::Owner && settings.installation_id != Some(requested) {
        return Err(Response::error(
            403,
            "installation_id does not match the configured GitHub installation",
        ));
    }
    Ok(requested)
}

fn github_error(error: &GithubError) -> Response {
    let status = match error {
        GithubError::NotConfigured => return Response::error(400, CONFIGURE),
        GithubError::Unauthorized | GithubError::NotFound => 400,
        GithubError::Http(_) | GithubError::Json(_) => 502,
    };
    Response::error(status, &error.to_string())
}
