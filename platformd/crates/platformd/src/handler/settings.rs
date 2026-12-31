use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::http::{api_bridge, route};
use crate::runtime::settings::{
    reconcile_needed, save, validate_and_normalize, RuntimeSettings, SettingsError,
};
use crate::transport::{Request, Response};
use axum::extract::{Request as HttpRequest, State};
use axum::routing::{get, post, put};
use axum::Router;
use platform_domain::{Limits, QuotaDefaults};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::Arc;

pub(crate) fn router(router: Router<Arc<Api>>) -> Router<Arc<Api>> {
    router
        .route("/api/settings", get(route!(get, get_settings)))
        .route("/api/settings", put(route!(put, put_settings)))
        .route("/api/settings/nix-gc", post(route!(post, trigger_nix_gc)))
}

fn get_settings(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, _| {
        Response::json(200, payload(api, None).to_string())
    })
}

fn put_settings(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, current| {
        let mut incoming: RuntimeSettings = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        if let Err(fields) = validate_and_normalize(&mut incoming) {
            return Response::error_with_fields(400, "invalid settings", &fields);
        }
        let mut path_errors = BTreeMap::new();
        path_errors.extend(api.branding_validate_paths(&mut incoming.branding));
        if !path_errors.is_empty() {
            return Response::error_with_fields(400, "invalid settings", &path_errors);
        }
        let _guard = api
            .settings_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(fields) = check_fleet_fit(api, &incoming) {
            return Response::error_with_fields(
                400,
                "current apps.yaml exceeds the proposed fleet limits",
                &fields,
            );
        }
        let before = api.config();
        let (updated, changed) = match save(api.config_path(), &before, &incoming) {
            Ok(result) => result,
            Err(SettingsError::Validation(fields)) => {
                return Response::error_with_fields(400, "invalid settings", &fields);
            }
            Err(SettingsError::ReadOnly(message)) => return Response::error(409, &message),
            Err(SettingsError::Io(message)) => return Response::error(500, &message),
        };
        if let Err(error) = api.branding_write_nginx_file(&updated) {
            eprintln!("platformd: cannot publish branding pages: {error}");
        }
        api.apply_config(updated.clone());
        let detail = if changed.is_empty() {
            "no keys changed".to_string()
        } else {
            changed.join(", ")
        };
        if let Ok(mut auth) = api.auth.write() {
            auth.audit.record(
                &current.account.username,
                "updated settings",
                None,
                Some(&detail),
                crate::unix_now(),
            );
        }
        crate::handler::auth::persist(api);
        let should_reconcile = reconcile_needed(&before, &updated);
        if should_reconcile {
            crate::reconcile::spawn(api);
        }
        Response::json(200, payload(api, Some(should_reconcile)).to_string())
    })
}

fn trigger_nix_gc(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Owner, |api, current| {
        api.projects.request_nix_gc();
        if let Ok(mut auth) = api.auth.write() {
            auth.audit.record(
                &current.account.username,
                "triggered nix gc",
                None,
                None,
                crate::unix_now(),
            );
        }
        crate::handler::auth::persist(api);
        Response::json(
            202,
            serde_json::json!({
                "queued": true,
                "nix_gc": api.projects.nix_gc_status(),
            })
            .to_string(),
        )
    })
}

fn check_fleet_fit(api: &Api, settings: &RuntimeSettings) -> Result<(), BTreeMap<String, String>> {
    if !settings.fleet.enforce_limits {
        return Ok(());
    }
    let Ok(raw) = api.spec_file().read() else {
        return Ok(());
    };
    if raw.trim().is_empty() {
        return Ok(());
    }
    let Ok(spec) = platform_domain::parse_fleet(&raw) else {
        return Ok(());
    };
    let Some(max_apps) = NonZeroUsize::new(settings.fleet.max_apps) else {
        return Err(BTreeMap::from([(
            "fleet.max_apps".into(),
            "must be at least 1".into(),
        )]));
    };
    let limits = Limits {
        max_apps,
        budget_mib: settings.fleet.budget_mib,
        enforce_limits: true,
    };
    let quota = QuotaDefaults {
        mib: settings.fleet.default_quota_mib,
        apps: settings.fleet.default_quota_apps,
    };
    if let Err(error) = crate::runtime::projects::merge::local_only(spec, limits, quota) {
        let message = error.to_string();
        let field = if message.contains("component")
            || message.contains("slot")
            || message.contains("max_apps")
        {
            "fleet.max_apps"
        } else {
            "fleet.budget_mib"
        };
        return Err(BTreeMap::from([(field.into(), message)]));
    }
    Ok(())
}

fn usage_summary(api: &Api) -> serde_json::Value {
    let (apps, budget_mib_used, projects) = api.fleet().map_or((0usize, 0u32, 0usize), |fleet| {
        let quota = api.config().policy.projects;
        let reserved = platform_domain::reserve(&fleet.projects, quota);
        let local_mib: u32 = fleet
            .apps
            .iter()
            .filter(|app| {
                matches!(
                    fleet.origins.get(&app.name),
                    Some(crate::runtime::projects::Origin::Local) | None
                )
            })
            .map(|app| app.mem.mib_value().saturating_add(app.kind.overhead_mib()))
            .sum();
        (
            fleet.apps.len(),
            local_mib.saturating_add(reserved.mib),
            fleet.projects.len(),
        )
    });
    serde_json::json!({
        "apps": apps,
        "budget_mib_used": budget_mib_used,
        "projects": projects,
    })
}

fn payload(api: &Api, reconcile_triggered: Option<bool>) -> serde_json::Value {
    let config = api.config();
    let mut host = serde_json::to_value(api.host_config_summary()).unwrap_or_default();
    if let Some(obj) = host.as_object_mut() {
        obj.insert(
            "branding_pages".into(),
            serde_json::json!(api.branding_detected_pages()),
        );
    }
    let mut value = serde_json::json!({
        "settings": RuntimeSettings::from_config(&config),
        "host": host,
        "nix_gc": api.projects.nix_gc_status(),
        "usage": usage_summary(api),
    });
    if let Some(triggered) = reconcile_triggered {
        value["reconcile_triggered"] = serde_json::json!(triggered);
    }
    value
}
