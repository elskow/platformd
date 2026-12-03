use crate::appform::AppForm;
use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::form::{violation_code, violation_field, FormErrors};
use crate::handler::auth::require_page_csrf;
use crate::runtime::repo::{write_yaml, Repo};
use crate::transport::{Request, Response};
use platform_domain::{render, App};

mod detail;
mod error;
mod group;
pub use detail::{detail, logs, CanOperate, DetailView};
pub use error::EditError;
pub use group::group;
pub use group::move_apps;

mod write;
pub use write::{delete, delete_app, env_save, update, update_app, write_secrets};
pub(crate) mod validate;
pub use validate::validate;

pub(crate) fn form_from_request(request: &Request) -> AppForm {
    AppForm {
        name: request.form("name").unwrap_or_default(),
        kind: request.form("kind").unwrap_or_else(|| "web".into()),
        health: request.form("health").unwrap_or_else(|| "http".into()),
        links: request.form("links").unwrap_or_default(),
        deployment: request.form("deployment").unwrap_or_default(),
        profile: request.form("profile").unwrap_or_default(),
        image: request.form("image").unwrap_or_default(),
        port: request.form("port").unwrap_or_default(),
        mem: request.form("mem").unwrap_or_default(),
        cpu: request.form("cpu").unwrap_or_default(),
        idle_timeout: request.form("idle_timeout").unwrap_or_default(),
        cold_start_budget: request.form("cold_start_budget").unwrap_or_default(),
        health_path: request.form("health_path").unwrap_or_default(),
        env_file: request.form("env_file").is_some(),
        volumes: read_volumes(request),
        backup_hour: request.form("backup_hour").unwrap_or_default(),
        backup_keep: request.form("backup_keep").unwrap_or_default(),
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
    f: impl FnOnce(&Api, &Session, AppForm, &str) -> Result<Outcome, EditError>,
) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let form = form_from_request(request);
    let target = crate::urls::app_detail(name);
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
    match f(api, &current, form, &raw) {
        Ok(outcome) => Response::redirect(&crate::urls::with_flash(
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
    Response::redirect(&crate::urls::with_flash(
        target,
        None,
        Some(&error.to_string()),
    ))
}

fn read_volumes(request: &Request) -> Vec<crate::appform::VolumeForm> {
    let mut volumes = Vec::new();
    for index in 0..4 {
        let name = request
            .form(&format!("volume_name_{index}"))
            .unwrap_or_default();
        let path = request
            .form(&format!("volume_path_{index}"))
            .unwrap_or_default();
        if !name.trim().is_empty() || !path.trim().is_empty() {
            volumes.push(crate::appform::VolumeForm { name, path });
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
