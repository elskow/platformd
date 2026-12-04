use crate::auth::Role;
use crate::context::Api;
use crate::handler::appform::AppForm;
use crate::handler::auth::require_page_csrf;
use crate::handler::form::FormErrors;
use crate::runtime::repo::Repo;
use crate::transport::{Request, Response};
use platform_domain::{removal_blocker, remove_app, retains_port, upsert, RemovalBlocker};

use super::{
    audit_record, mutate, parse_apps, reconcile_in_background, write_commit, EditError, Outcome,
};

pub fn update_app(api: &Api, actor: &str, name: &str, form: &AppForm) -> Result<(), EditError> {
    let repo = api.repo().map_err(|e| e.to_string())?;
    let raw = repo.read().map_err(|e| e.to_string())?;
    update_app_in(api, actor, name, form, &repo, &raw)
}

fn update_app_in(
    api: &Api,
    actor: &str,
    name: &str,
    form: &AppForm,
    repo: &Repo,
    raw: &str,
) -> Result<(), EditError> {
    let app = form.to_app()?;
    if app.name.as_str() != name {
        return Err(EditError::RenameUnsupported {
            from: name.to_string(),
            to: app.name.to_string(),
        });
    }
    let mut apps = parse_apps(raw)?;
    let Some(existing) = apps.iter().find(|a| a.name.as_str() == name) else {
        return Err(EditError::NotDeclared(name.to_string()));
    };
    if !retains_port(existing, &app.port) {
        return Err(EditError::PortUnsupported);
    }
    let mut app = app;
    app.env = existing.env.clone();
    upsert(&mut apps, app);
    write_commit(
        repo,
        &apps,
        &format!("update {name}"),
        api.config.policy.fleet,
    )?;
    audit_record(api, actor, "updated app", name, None);
    reconcile_in_background(api);
    Ok(())
}

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, form, repo, raw| {
        save_env(api, name, request)?;
        update_app_in(api, &current.account.username, name, &form, repo, raw)?;
        Ok(Outcome {
            target: crate::handler::urls::app_detail(name),
            notice: format!("Saved {name}."),
        })
    })
}

fn save_env(api: &Api, name: &str, request: &Request) -> Result<(), EditError> {
    let text = request.form("env_text").unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(());
    }
    crate::runtime::envfiles::write(&api.env_root(), name, &text)
        .map(|_| ())
        .map_err(|e| EditError::Invalid(FormErrors::global(e.to_string())))
}

fn delete_app_in(
    api: &Api,
    actor: &str,
    name: &str,
    repo: &Repo,
    raw: &str,
) -> Result<(), EditError> {
    let target = platform_domain::Name::new(name).map_err(|_| {
        EditError::Invalid(FormErrors::global(format!("invalid app name {name:?}")))
    })?;
    let mut apps = parse_apps(raw)?;
    match removal_blocker(&apps, &target) {
        Ok(()) => {}
        Err(RemovalBlocker::LastWorkload) => return Err(EditError::LastWorkloadStopped),
        Err(RemovalBlocker::LinkedBy(dependents)) => {
            return Err(EditError::LinkedBy {
                name: name.to_string(),
                dependents: dependents.iter().map(ToString::to_string).collect(),
            })
        }
    }
    if !remove_app(&mut apps, &target) {
        return Err(EditError::NotDeclared(name.to_string()));
    }
    write_commit(
        repo,
        &apps,
        &format!("remove {name}"),
        api.config.policy.fleet,
    )?;
    audit_record(api, actor, "deleted app", name, None);
    reconcile_in_background(api);
    Ok(())
}

pub fn delete_app(api: &Api, actor: &str, name: &str) -> Result<(), String> {
    let repo = api.repo().map_err(|e| e.to_string())?;
    let raw = repo.read().map_err(|e| e.to_string())?;
    delete_app_in(api, actor, name, &repo, &raw).map_err(|e| e.to_string())
}

pub fn delete(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, _form, repo, raw| {
        delete_app_in(api, &current.account.username, name, repo, raw)?;
        Ok(Outcome {
            target: crate::handler::urls::APPS.to_string(),
            notice: format!("Deleted {name}."),
        })
    })
}

pub fn env_save(api: &Api, request: &Request, name: &str) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let target = crate::handler::urls::app_env(name);
    if platform_domain::Name::new(name).is_err() {
        return Response::redirect(&crate::handler::urls::with_flash(
            crate::handler::urls::APPS,
            None,
            Some("That app name is not valid."),
        ));
    }
    let content = request.form("content").unwrap_or_default();
    match write_secrets(api, &current.account.username, name, &content) {
        Ok(()) => Response::redirect(&crate::handler::urls::with_flash(
            &crate::handler::urls::app_detail(name),
            Some(&format!("Secrets saved for {name}.")),
            None,
        )),
        Err(error) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&error),
        )),
    }
}

pub fn write_secrets(api: &Api, actor: &str, name: &str, content: &str) -> Result<(), String> {
    if content.trim().is_empty() {
        return Err("A secrets file cannot be empty.".to_string());
    }
    let path = crate::runtime::envfiles::write(&api.env_root(), name, content)
        .map_err(|e| format!("Cannot save the secrets file: {e}."))?;
    audit_record(
        api,
        actor,
        "saved env file",
        name,
        Some(&format!("{}", path.display())),
    );
    reconcile_in_background(api);
    Ok(())
}
