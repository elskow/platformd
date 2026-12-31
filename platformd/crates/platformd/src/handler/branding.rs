use crate::auth::Role;
use crate::context::{Api, BrandingAsset};
use crate::handler::api_auth::with_session;
use crate::handler::http::{api_bridge, api_bridge_inline, error, RequestView};
use crate::runtime::branding::{AssetKind, MAX_FAVICON_BYTES, MAX_LOGO_BYTES};
use crate::runtime::settings::{save, RuntimeSettings, SettingsError};
use crate::transport::{Request, Response};
use axum::{
    body::Body,
    extract::{Request as HttpRequest, State},
    http::{header, HeaderMap, StatusCode},
    response::Response as HttpResponse,
    routing::{get, put},
    Router,
};
use http_body_util::{BodyExt, Limited};
use std::sync::Arc;

const SVG_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'";

pub(crate) fn router(router: Router<Arc<Api>>) -> Router<Arc<Api>> {
    router
        .route("/api/branding", get(get_branding))
        .route("/api/branding/logo", get(get_logo))
        .route("/api/branding/custom.css", get(get_custom_css))
        .route(
            "/api/settings/branding/logo",
            put(upload_logo).delete(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    api_bridge(api, request, delete_logo).await
                },
            ),
        )
        .route(
            "/api/settings/branding/favicon",
            put(upload_favicon).delete(
                |State(api): State<Arc<Api>>, request: HttpRequest| async move {
                    api_bridge(api, request, delete_favicon).await
                },
            ),
        )
}

async fn get_branding(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    api_bridge_inline(api, request, |api, _: &RequestView<'_>| {
        let config = api.config();
        let b = &config.branding;
        let body = serde_json::json!({
            "name": b.name,
            "root_mode": b.root_mode,
            "has_logo": b.logo_path.is_some(),
            "has_favicon": b.favicon_path.is_some(),
            "accent_color": b.accent_color,
            "has_custom_css": b.custom_css_path.is_some(),
            "support_url": b.support_url,
            "footer_text": b.footer_text,
            "show_powered_by": b.show_powered_by,
        });
        Response::json(200, body.to_string())
    })
    .await
}

#[derive(Clone, Copy)]
pub(crate) enum FaviconFallback {
    Svg(&'static str),
    Redirect,
}

fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| {
            value.split(',').any(|part| {
                let candidate = part.trim();
                candidate == "*" || candidate == etag || candidate.strip_prefix("W/") == Some(etag)
            })
        })
}

pub(crate) fn cached_asset_response(
    asset: BrandingAsset,
    headers: Option<&HeaderMap>,
) -> HttpResponse {
    let not_modified = headers.is_some_and(|headers| etag_matches(headers, &asset.etag));
    let mut builder = HttpResponse::builder()
        .status(if not_modified {
            StatusCode::NOT_MODIFIED
        } else {
            StatusCode::OK
        })
        .header(header::ETAG, &asset.etag)
        .header(header::LAST_MODIFIED, &asset.last_modified)
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::CONTENT_TYPE, asset.content_type)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if asset.is_svg {
        builder = builder.header(header::CONTENT_SECURITY_POLICY, SVG_CSP);
    }
    if not_modified {
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"));
    }
    builder
        .body(Body::from(asset.bytes))
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

pub(crate) fn favicon_http(
    api: &Api,
    fallback: FaviconFallback,
    headers: &HeaderMap,
) -> HttpResponse {
    if let Some(asset) = api.branding_favicon() {
        return cached_asset_response(asset, Some(headers));
    }
    match fallback {
        FaviconFallback::Svg(default_svg) => HttpResponse::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/svg+xml")
            .header(header::CACHE_CONTROL, "no-cache")
            .body(Body::from(default_svg))
            .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response")),
        FaviconFallback::Redirect => HttpResponse::builder()
            .status(StatusCode::PERMANENT_REDIRECT)
            .header(header::LOCATION, "/favicon.svg")
            .body(Body::empty())
            .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response")),
    }
}

async fn get_logo(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    let Some(asset) = api.branding_logo() else {
        return error(StatusCode::NOT_FOUND, "no custom logo configured");
    };
    cached_asset_response(asset, Some(request.headers()))
}

async fn get_custom_css(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    if let Some(asset) = api.branding_custom_css() {
        return cached_asset_response(asset, Some(request.headers()));
    }
    HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/css; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::empty())
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "invalid response"))
}

async fn upload_logo(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    upload_asset(api, request, AssetKind::Logo, MAX_LOGO_BYTES).await
}

async fn upload_favicon(State(api): State<Arc<Api>>, request: HttpRequest) -> HttpResponse {
    upload_asset(api, request, AssetKind::Favicon, MAX_FAVICON_BYTES).await
}

#[expect(
    clippy::too_many_lines,
    reason = "upload handler keeps authorization, staging, config save, commit, publication, and audit in one ordered transaction"
)]
async fn upload_asset(
    api: Arc<Api>,
    request: HttpRequest,
    kind: AssetKind,
    limit: usize,
) -> HttpResponse {
    let (parts, body) = request.into_parts();
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = match Limited::new(body, limit).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => {
            return error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "uploaded branding file is too large",
            )
        }
    };
    let mut headers = std::collections::BTreeMap::new();
    for (name, value) in &parts.headers {
        if let Ok(text) = value.to_str() {
            headers.insert(name.as_str().to_ascii_lowercase(), text.to_string());
        }
    }
    let req = Request {
        method: "PUT".to_string(),
        path: parts.uri.path().to_string(),
        query: std::collections::BTreeMap::new(),
        headers,
        body: String::new(),
        client_ip: None,
    };

    let result = tokio::task::spawn_blocking(move || {
        with_session(&req, &api, Role::Owner, |api, current| {
            let _guard = api
                .settings_lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let before = api.config();
            let staged = match api.branding_stage_asset(kind, &content_type, &bytes) {
                Ok(staged) => staged,
                Err(message) => return Response::error(400, &message),
            };
            let saved_rel = staged.relative().to_path_buf();
            let mut next = RuntimeSettings::from_config(&before);
            match kind {
                AssetKind::Logo => next.branding.logo_path = Some(saved_rel.clone()),
                AssetKind::Favicon => next.branding.favicon_path = Some(saved_rel.clone()),
            }
            let (updated, _) = match save(api.config_path(), &before, &next) {
                Ok(res) => res,
                Err(SettingsError::ReadOnly(msg)) => {
                    staged.discard();
                    return Response::error(409, &msg);
                }
                Err(SettingsError::Validation(_)) => {
                    staged.discard();
                    return Response::error(400, "invalid branding setting");
                }
                Err(SettingsError::Io(msg)) => {
                    staged.discard();
                    return Response::error(500, &msg);
                }
            };
            if let Err(message) = staged.commit() {
                let restore = RuntimeSettings::from_config(&before);
                if let Err(error) = save(api.config_path(), &before, &restore) {
                    eprintln!("platformd: cannot restore branding config: {error:?}");
                }
                return Response::error(500, &message);
            }
            if let Err(error) = api.branding_write_nginx_file(&updated) {
                eprintln!("platformd: cannot publish branding pages: {error}");
            }
            api.apply_config(updated);
            let label = match kind {
                AssetKind::Logo => "updated branding logo",
                AssetKind::Favicon => "updated branding favicon",
            };
            if let Ok(mut auth) = api.auth.write() {
                auth.audit.record(
                    &current.account.username,
                    label,
                    None,
                    None,
                    crate::unix_now(),
                );
            }
            crate::handler::auth::persist(api);
            Response::json(
                200,
                serde_json::json!({ "saved": true, "path": saved_rel.display().to_string() })
                    .to_string(),
            )
        })
    })
    .await;

    match result {
        Ok(response) => crate::handler::http::into_http(response),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "upload handler panicked"),
    }
}

fn delete_logo(api: &Api, request: &Request) -> Response {
    delete_asset(api, request, AssetKind::Logo)
}

fn delete_favicon(api: &Api, request: &Request) -> Response {
    delete_asset(api, request, AssetKind::Favicon)
}

fn delete_asset(api: &Api, request: &Request, kind: AssetKind) -> Response {
    with_session(request, api, Role::Owner, |api, current| {
        let _guard = api
            .settings_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = api.config();
        let mut next = RuntimeSettings::from_config(&before);
        match kind {
            AssetKind::Logo => next.branding.logo_path = None,
            AssetKind::Favicon => next.branding.favicon_path = None,
        }
        let (updated, _) = match save(api.config_path(), &before, &next) {
            Ok(res) => res,
            Err(SettingsError::ReadOnly(msg)) => return Response::error(409, &msg),
            Err(SettingsError::Validation(_)) => {
                return Response::error(400, "invalid branding setting")
            }
            Err(SettingsError::Io(msg)) => return Response::error(500, &msg),
        };
        api.branding_remove_asset(kind);
        if let Err(error) = api.branding_write_nginx_file(&updated) {
            eprintln!("platformd: cannot publish branding pages: {error}");
        }
        api.apply_config(updated);
        let label = match kind {
            AssetKind::Logo => "removed branding logo",
            AssetKind::Favicon => "removed branding favicon",
        };
        if let Ok(mut auth) = api.auth.write() {
            auth.audit.record(
                &current.account.username,
                label,
                None,
                None,
                crate::unix_now(),
            );
        }
        crate::handler::auth::persist(api);
        Response::json(200, serde_json::json!({ "removed": true }).to_string())
    })
}
