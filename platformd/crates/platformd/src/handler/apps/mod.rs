use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::appform::AppForm;
use crate::handler::auth::require_page_csrf;
use crate::handler::form::{violation_code, violation_field, FormErrors};
use crate::runtime::spec_file::{SpecError, SpecFile};
use crate::transport::{Request, Response};
use platform_domain::{render_fleet, App, FleetSpec, QuotaDefaults};
use std::collections::BTreeMap;

mod detail;
mod error;
mod group;
pub use detail::{logs, CanOperate, DetailView};
pub use error::EditError;
pub use group::group;
pub use group::move_apps;

mod write;
pub use write::{
    delete, delete_app, delete_app_typed, delete_deployment, env_save, update, update_app,
    write_secrets,
};
pub(crate) mod validate;
pub use validate::validate;

pub(crate) fn form_from_request(request: &Request) -> AppForm {
    let form = request.form_map();
    let field = |name: &str| form.get(name).cloned().unwrap_or_default();
    AppForm {
        name: field("name"),
        kind: form.get("kind").cloned().unwrap_or_else(|| "web".into()),
        health: form.get("health").cloned().unwrap_or_else(|| "http".into()),
        links: field("links"),
        deployment: field("deployment"),
        image: field("image"),
        port: field("port"),
        command: field("command"),
        mem: field("mem"),
        cpu: field("cpu"),
        idle_timeout: field("idle_timeout"),
        cold_start_budget: field("cold_start_budget"),
        always_on: form
            .get("always_on")
            .is_some_and(|v| matches!(v.as_str(), "true" | "1" | "on")),
        health_path: field("health_path"),
        env_file: form.contains_key("env_file"),
        volumes: read_volumes(&form),
        backup_hour: field("backup_hour"),
        backup_keep: field("backup_keep"),
    }
}

pub(crate) struct Outcome {
    pub target: String,
    pub notice: String,
}

fn mutate(
    api: &Api,
    request: &Request,
    name: &str,
    f: impl FnOnce(&Api, &Session, AppForm, &SpecFile, &str) -> Result<Outcome, EditError>,
) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let form = form_from_request(request);
    let target = crate::handler::urls::app_detail(name);
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = match spec.read() {
        Ok(raw) => raw,
        Err(e) => {
            return edit_error_response(
                &target,
                &EditError::Invalid(FormErrors::global(spec_read_error(&e))),
            )
        }
    };
    match f(api, &current, form, &spec, &raw) {
        Ok(outcome) => Response::redirect(&crate::handler::urls::with_flash(
            &outcome.target,
            Some(&outcome.notice),
            None,
        )),
        Err(error @ EditError::ManagedByProject { .. }) => Response::error(409, &error.to_string()),
        Err(error) => edit_error_response(&target, &error),
    }
}

pub(crate) fn spec_read_error(error: &SpecError) -> String {
    let SpecError::Io { path, source } = error;
    if source.kind() == std::io::ErrorKind::NotFound {
        return format!(
            "{} is missing; create it with `apps: []` or set [spec] path",
            path.display()
        );
    }
    error.to_string()
}

fn edit_error_response(target: &str, error: &EditError) -> Response {
    Response::redirect(&crate::handler::urls::with_flash(
        target,
        None,
        Some(&error.to_string()),
    ))
}

fn read_volumes(form: &BTreeMap<String, String>) -> Vec<crate::handler::appform::VolumeForm> {
    let value = |name: &str| form.get(name).cloned().unwrap_or_default();
    let mut volumes = Vec::new();
    for index in 0..4 {
        let name = value(&format!("volume_name_{index}"));
        let path = value(&format!("volume_path_{index}"));
        if !name.trim().is_empty() || !path.trim().is_empty() {
            volumes.push(crate::handler::appform::VolumeForm { name, path });
        }
    }
    volumes
}

pub(crate) fn parse_fleet(raw: &str) -> Result<FleetSpec, EditError> {
    platform_domain::parse_fleet(raw)
        .map_err(|e| EditError::Invalid(FormErrors::global(e.to_string())))
}

pub(crate) fn project_owned(api: &Api, name: &str) -> Option<String> {
    let name = platform_domain::Name::new(name).ok()?;
    let fleet = api.fleet().ok()?;
    fleet
        .origins
        .get(&name)
        .and_then(crate::runtime::projects::Origin::project_name)
        .map(str::to_string)
}

pub(crate) fn project_owned_error(name: &str, project: &str) -> EditError {
    EditError::ManagedByProject {
        name: name.to_string(),
        project: project.to_string(),
    }
}

pub(crate) fn write_spec(
    spec: &SpecFile,
    apps: &[App],
    fleet: &FleetSpec,
    limits: platform_domain::Limits,
    quota: QuotaDefaults,
) -> Result<(), EditError> {
    let candidate = FleetSpec {
        apps: apps.to_vec(),
        projects: fleet.projects.clone(),
        routes: fleet.routes.clone(),
    };
    let reserved = platform_domain::reserve(&fleet.projects, quota);
    let local_limits = platform_domain::local_limits(limits, reserved, apps.len())
        .map_err(|e| EditError::Invalid(FormErrors::field("spec", "quota", e.to_string())))?;
    platform_domain::validate_with(apps.to_vec(), local_limits).map_err(|e| {
        EditError::Invalid(FormErrors::field(
            violation_field(&e),
            violation_code(&e),
            e.to_string(),
        ))
    })?;
    platform_domain::validate_fleet(&candidate, limits, quota)
        .map_err(|e| EditError::Invalid(FormErrors::field("spec", "invalid", e.to_string())))?;
    spec.write(&render_fleet(
        &candidate.apps,
        &candidate.projects,
        &candidate.routes,
    ))
    .map_err(|e| EditError::Repo(e.to_string()))?;
    Ok(())
}

pub(crate) fn reconcile_in_background(api: &Api) {
    crate::reconcile::spawn(api);
}

pub(crate) fn audit_record(
    api: &Api,
    actor: &str,
    action: &str,
    subject: &str,
    detail: Option<&str>,
) {
    let Ok(mut guard) = api.auth.write() else {
        return;
    };
    guard
        .audit
        .record(actor, action, Some(subject), detail, crate::unix_now());
    drop(guard);
    crate::handler::auth::persist(api);
}
