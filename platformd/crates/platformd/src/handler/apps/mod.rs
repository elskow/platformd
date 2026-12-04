use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::appform::AppForm;
use crate::handler::auth::require_page_csrf;
use crate::handler::form::{violation_code, violation_field, FormErrors};
use crate::runtime::repo::{write_yaml, Repo};
use crate::transport::{Request, Response};
use platform_domain::{render, App};
use std::collections::BTreeMap;

mod detail;
mod error;
mod group;
pub use detail::{logs, CanOperate, DetailView};
pub use error::EditError;
pub use group::group;
pub use group::move_apps;

mod write;
pub use write::{delete, delete_app, env_save, update, update_app, write_secrets};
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
        profile: field("profile"),
        image: field("image"),
        port: field("port"),
        mem: field("mem"),
        cpu: field("cpu"),
        idle_timeout: field("idle_timeout"),
        cold_start_budget: field("cold_start_budget"),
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
    f: impl FnOnce(&Api, &Session, AppForm, &Repo, &str) -> Result<Outcome, EditError>,
) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let form = form_from_request(request);
    let target = crate::handler::urls::app_detail(name);
    let repo = match api.repo() {
        Ok(repo) => repo,
        Err(e) => {
            return edit_error_response(
                &target,
                &EditError::Invalid(FormErrors::global(e.to_string())),
            )
        }
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(e) => {
            return edit_error_response(
                &target,
                &EditError::Invalid(FormErrors::global(repo_read_error(&e))),
            )
        }
    };
    match f(api, &current, form, &repo, &raw) {
        Ok(outcome) => Response::redirect(&crate::handler::urls::with_flash(
            &outcome.target,
            Some(&outcome.notice),
            None,
        )),
        Err(error) => edit_error_response(&target, &error),
    }
}

pub(crate) fn repo_read_error(error: &crate::runtime::repo::RepoError) -> String {
    if let crate::runtime::repo::RepoError::Io { path, source } = error {
        if source.kind() == std::io::ErrorKind::NotFound {
            return format!(
                "{} is missing; create it with `apps: []` or set [git] repo_url",
                path.display()
            );
        }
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

fn parse_apps(raw: &str) -> Result<Vec<App>, EditError> {
    platform_domain::parse(raw).map_err(|e| EditError::Invalid(FormErrors::global(e.to_string())))
}

pub(crate) fn write_commit(
    repo: &Repo,
    apps: &[App],
    message: &str,
    limits: platform_domain::Limits,
) -> Result<(), EditError> {
    platform_domain::validate_with(apps.to_vec(), limits).map_err(|e| {
        EditError::Invalid(FormErrors::field(
            violation_field(&e),
            violation_code(&e),
            e.to_string(),
        ))
    })?;
    write_yaml(repo, &render(apps)).map_err(|e| EditError::Repo(e.to_string()))?;
    repo.commit(message)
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
