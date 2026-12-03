use crate::appform::AppForm;
use crate::auth::Role;
use crate::context::Api;
use crate::form::FormErrors;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};
use platform_domain::{remove_app, upsert, App};

use super::{
    audit_record, mutate, parse_apps, reconcile_in_background, write_commit, EditError, Outcome,
};

pub fn update_app(api: &Api, actor: &str, name: &str, form: &AppForm) -> Result<(), EditError> {
    let app = form.to_app()?;
    if app.name.as_str() != name {
        return Err(EditError::RenameUnsupported {
            from: name.to_string(),
            to: app.name.to_string(),
        });
    }
    let repo = api.repo().map_err(|e| e.to_string())?;
    let raw = repo.read().map_err(|e| e.to_string())?;
    let mut apps = parse_apps(&raw)?;
    let Some(existing) = apps.iter().find(|a| a.name.as_str() == name) else {
        return Err(EditError::NotDeclared(name.to_string()));
    };
    reject_port_change(existing, form)?;
    let mut app = app;
    app.env = existing.env.clone();
    upsert(&mut apps, app);
    write_commit(
        &repo,
        &apps,
        &format!("update {name}"),
        api.config.budget_mib,
    )?;
    audit_record(api, actor, "updated app", name, None);
    reconcile_in_background(api);
    Ok(())
}

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, form, _raw| {
        // Write the env file before the commit, as the inline handler did: a failed
        // write must leave apps.yaml untouched.
        save_env(api, name, request)?;
        update_app(api, &current.account.username, name, &form)?;
        Ok(Outcome {
            target: crate::urls::app_detail(name),
            notice: format!("Saved {name}."),
        })
    })
}

/// Persist the env body submitted with the page form, if any.
fn save_env(api: &Api, name: &str, request: &Request) -> Result<(), EditError> {
    let text = request.form("env_text").unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(());
    }
    crate::runtime::envfiles::write(&api.env_root(), name, &text)
        .map(|_| ())
        .map_err(|e| EditError::Invalid(FormErrors::global(e.to_string())))
}

fn reject_port_change(existing: &App, form: &AppForm) -> Result<(), EditError> {
    if form.port.trim() == existing.port.get().to_string() {
        Ok(())
    } else {
        Err(EditError::PortUnsupported)
    }
}

pub fn delete_app(api: &Api, actor: &str, name: &str) -> Result<(), String> {
    let repo = api.repo().map_err(|e| e.to_string())?;
    let raw = repo.read().map_err(|e| e.to_string())?;
    let target =
        platform_domain::Name::new(name).map_err(|_| format!("invalid app name {name:?}"))?;
    let mut apps = parse_apps(&raw).map_err(|e| e.to_string())?;
    if apps.len() == 1 && apps[0].name == target {
        return Err(EditError::LastWorkloadStopped.to_string());
    }
    let dependents = apps
        .iter()
        .filter(|app| app.links.iter().any(|link| link == &target))
        .map(|app| app.name.to_string())
        .collect::<Vec<_>>();
    if !dependents.is_empty() {
        return Err(EditError::LinkedBy {
            name: name.to_string(),
            dependents,
        }
        .to_string());
    }
    if !remove_app(&mut apps, &target) {
        return Err(EditError::NotDeclared(name.to_string()).to_string());
    }
    write_commit(
        &repo,
        &apps,
        &format!("remove {name}"),
        api.config.budget_mib,
    )
    .map_err(|e| e.to_string())?;
    audit_record(api, actor, "deleted app", name, None);
    reconcile_in_background(api);
    Ok(())
}

pub fn delete(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, _form, raw| {
        let Ok(target) = platform_domain::Name::new(name) else {
            return Err(EditError::Invalid(FormErrors::global(format!(
                "invalid app name {name:?}"
            ))));
        };
        let repo = api.repo().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(raw)?;
        if apps.len() == 1 && apps[0].name == target {
            return Err(EditError::LastWorkloadStopped);
        }
        let dependents = apps
            .iter()
            .filter(|app| app.links.iter().any(|link| link == &target))
            .map(|app| app.name.to_string())
            .collect::<Vec<_>>();
        if !dependents.is_empty() {
            return Err(EditError::LinkedBy {
                name: name.to_string(),
                dependents,
            });
        }
        if !remove_app(&mut apps, &target) {
            return Err(EditError::NotDeclared(name.to_string()));
        }
        write_commit(
            &repo,
            &apps,
            &format!("remove {name}"),
            api.config.budget_mib,
        )?;
        audit_record(api, &current.account.username, "deleted app", name, None);
        Ok(Outcome {
            target: crate::urls::APPS.to_string(),
            notice: {
                reconcile_in_background(api);
                format!("Deleted {name}.")
            },
        })
    })
}

pub fn env_save(api: &Api, request: &Request, name: &str) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let target = crate::urls::app_env(name);
    if platform_domain::Name::new(name).is_err() {
        return Response::redirect(&crate::urls::with_flash(
            crate::urls::APPS,
            None,
            Some("That app name is not valid."),
        ));
    }
    let content = request.form("content").unwrap_or_default();
    match write_secrets(api, &current.account.username, name, &content) {
        Ok(()) => Response::redirect(&crate::urls::with_flash(
            &crate::urls::app_detail(name),
            Some(&format!("Secrets saved for {name}.")),
            None,
        )),
        Err(error) => Response::redirect(&crate::urls::with_flash(&target, None, Some(&error))),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(port: u16) -> App {
        let mut form = AppForm::blank();
        form.name = "e2e-web".to_string();
        form.image =
            "registry/web:1@sha256:1111111111111111111111111111111111111111111111111111111111111111"
                .to_string();
        form.port = port.to_string();
        form.to_app().expect("fixture form is valid")
    }

    #[test]
    fn rejects_port_change() {
        let existing = fixture(8101);
        let mut form = AppForm::from_app(&existing);
        form.port = "8102".to_string();
        assert_eq!(
            reject_port_change(&existing, &form),
            Err(EditError::PortUnsupported)
        );
        let mut unchanged = AppForm::from_app(&existing);
        unchanged.port = format!(" {} ", existing.port.get());
        assert_eq!(reject_port_change(&existing, &unchanged), Ok(()));
    }
}
