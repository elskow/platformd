use crate::auth::Role;
use crate::context::Api;
use crate::handler::appform::AppForm;
use crate::handler::auth::require_page_csrf;
use crate::handler::form::FormErrors;
use crate::runtime::spec_file::SpecFile;
use crate::transport::{Request, Response};
use platform_domain::{removal_blocker, remove_app, retains_port, upsert, RemovalBlocker};

use super::{
    audit_record, mutate, parse_fleet, reconcile_in_background, write_spec, EditError, Outcome,
};

pub fn update_app(api: &Api, actor: &str, name: &str, form: &AppForm) -> Result<(), EditError> {
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec.read().map_err(|e| e.to_string())?;
    update_app_in(api, actor, name, form, &spec, &raw)
}

fn update_app_in(
    api: &Api,
    actor: &str,
    name: &str,
    form: &AppForm,
    spec: &SpecFile,
    raw: &str,
) -> Result<(), EditError> {
    if let Some(project) = super::project_owned(api, name) {
        return Err(super::project_owned_error(name, &project));
    }
    let app = form.to_app()?;
    if app.name.as_str() != name {
        return Err(EditError::RenameUnsupported {
            from: name.to_string(),
            to: app.name.to_string(),
        });
    }
    let fleet = parse_fleet(raw)?;
    let mut apps = fleet.apps.clone();
    let Some(existing) = apps.iter().find(|a| a.name.as_str() == name) else {
        return Err(EditError::NotDeclared(name.to_string()));
    };
    if !retains_port(existing, &app.port) {
        return Err(EditError::PortUnsupported);
    }
    let mut app = app;
    app.env = existing.env.clone();
    upsert(&mut apps, app);
    let config = api.config();
    write_spec(
        spec,
        &apps,
        &fleet,
        config.policy.fleet,
        config.policy.projects,
    )?;
    audit_record(api, actor, "updated app", name, None);
    reconcile_in_background(api);
    Ok(())
}

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, form, spec, raw| {
        if let Some(project) = super::project_owned(api, name) {
            return Err(super::project_owned_error(name, &project));
        }
        platform_domain::Name::new(name).map_err(|_| {
            EditError::Invalid(FormErrors::global(format!("invalid app name {name:?}")))
        })?;
        let app = form.to_app()?;
        if app.name.as_str() != name {
            return Err(EditError::RenameUnsupported {
                from: name.to_string(),
                to: app.name.to_string(),
            });
        }
        let fleet = parse_fleet(raw)?;
        let Some(existing) = fleet.apps.iter().find(|a| a.name.as_str() == name) else {
            return Err(EditError::NotDeclared(name.to_string()));
        };
        if !retains_port(existing, &app.port) {
            return Err(EditError::PortUnsupported);
        }
        save_env(api, name, request)?;
        update_app_in(api, &current.account.username, name, &form, spec, raw)?;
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
    spec: &SpecFile,
    raw: &str,
) -> Result<(), EditError> {
    if let Some(project) = super::project_owned(api, name) {
        return Err(super::project_owned_error(name, &project));
    }
    let target = platform_domain::Name::new(name).map_err(|_| {
        EditError::Invalid(FormErrors::global(format!("invalid app name {name:?}")))
    })?;
    let fleet = parse_fleet(raw)?;
    let mut apps = fleet.apps.clone();
    match removal_blocker(&apps, &target) {
        Ok(()) | Err(RemovalBlocker::LastWorkload) => {}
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
    let mut updated_fleet = fleet;
    updated_fleet.routes.retain(|route| route.name != target);
    let config = api.config();
    write_spec(
        spec,
        &apps,
        &updated_fleet,
        config.policy.fleet,
        config.policy.projects,
    )?;
    let _ = crate::runtime::Ports::remove(&api.ports_tbl_path(), std::slice::from_ref(&target));
    audit_record(api, actor, "deleted app", name, None);
    api.notify_state();
    reconcile_in_background(api);
    Ok(())
}

pub fn delete_app(api: &Api, actor: &str, name: &str) -> Result<(), String> {
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec.read().map_err(|e| e.to_string())?;
    delete_app_in(api, actor, name, &spec, &raw).map_err(|e| e.to_string())
}

pub fn delete_app_typed(api: &Api, actor: &str, name: &str) -> Result<(), EditError> {
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec.read().map_err(|e| e.to_string())?;
    delete_app_in(api, actor, name, &spec, &raw)
}

pub fn delete_deployment(api: &Api, actor: &str, name: &str) -> Result<usize, EditError> {
    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec.read().map_err(|e| e.to_string())?;
    delete_deployment_in(api, actor, name, &spec, &raw)
}

fn delete_deployment_in(
    api: &Api,
    actor: &str,
    name: &str,
    spec: &SpecFile,
    raw: &str,
) -> Result<usize, EditError> {
    let fleet = parse_fleet(raw)?;
    let members: Vec<platform_domain::Name> = fleet
        .apps
        .iter()
        .filter(|app| {
            app.deployment
                .as_ref()
                .is_some_and(|deployment| deployment.as_str() == name)
        })
        .map(|app| app.name.clone())
        .collect();
    let merged = api.fleet().map_err(EditError::from)?;
    if members.is_empty() {
        if let Some((app, project)) = merged
            .origins
            .iter()
            .find_map(|(app, origin)| match origin {
                crate::runtime::projects::Origin::Project(project) if project == name => {
                    Some((app.clone(), project.clone()))
                }
                _ => None,
            })
        {
            return Err(super::project_owned_error(app.as_str(), &project));
        }
        return Err(EditError::NotDeclared(format!("deployment {name}")));
    }
    for member in &members {
        if let Some(origin) = merged.origins.get(member) {
            match origin {
                crate::runtime::projects::Origin::Project(project) => {
                    return Err(super::project_owned_error(member.as_str(), project));
                }
                crate::runtime::projects::Origin::Local => {}
            }
        }
    }
    let mut apps = fleet.apps.clone();
    apps.retain(|app| !members.contains(&app.name));
    let mut updated_fleet = fleet;
    updated_fleet
        .routes
        .retain(|route| !members.contains(&route.name));
    let config = api.config();
    write_spec(
        spec,
        &apps,
        &updated_fleet,
        config.policy.fleet,
        config.policy.projects,
    )?;
    let _ = crate::runtime::Ports::remove(&api.ports_tbl_path(), &members);
    audit_record(
        api,
        actor,
        "deleted deployment",
        name,
        Some(&format!("{} apps", members.len())),
    );
    api.notify_state();
    reconcile_in_background(api);
    Ok(members.len())
}

pub fn delete(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, name, |api, current, _form, spec, raw| {
        delete_app_in(api, &current.account.username, name, spec, raw)?;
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
        Ok(restarted) => Response::redirect(&crate::handler::urls::with_flash(
            &crate::handler::urls::app_detail(name),
            Some(&if restarted {
                format!("Secrets saved and {name} restarted.")
            } else {
                format!("Secrets saved for {name}.")
            }),
            None,
        )),
        Err(error) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&error),
        )),
    }
}

pub fn write_secrets(api: &Api, actor: &str, name: &str, content: &str) -> Result<bool, String> {
    if content.trim().is_empty() {
        return Err("A secrets file cannot be empty.".to_string());
    }
    let parsed_name = platform_domain::Name::new(name).map_err(|e| e.to_string())?;
    let path = {
        let spec_guard = api
            .spec_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let merged = api.fleet()?;
        if !merged.apps.iter().any(|app| app.name == parsed_name) {
            return Err(format!("no app named {name}"));
        }
        let path = crate::runtime::envfiles::write(&api.env_root(), name, content)
            .map_err(|e| format!("Cannot save the secrets file: {e}."))?;
        let spec = api.spec_file();
        let raw = spec.read().map_err(|e| e.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|e| e.to_string())?;
        let mut apps = fleet.apps.clone();
        if let Some(app) = apps.iter_mut().find(|a| a.name == parsed_name) {
            if app.env_file.is_none() {
                let config = api.config();
                app.env_file = Some(format!("{name}.env"));
                write_spec(
                    &spec,
                    &apps,
                    &fleet,
                    config.policy.fleet,
                    config.policy.projects,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        drop(spec_guard);
        path
    };
    audit_record(
        api,
        actor,
        "saved env file",
        name,
        Some(&format!("{}", path.display())),
    );
    let mut restarted = false;
    if api.config().manage_systemd {
        if let Ok(app_name) = platform_domain::Name::new(name) {
            use crate::runtime::activation::Activation;
            let node = crate::runtime::activation::Systemd;
            if node
                .inspect(&app_name)
                .is_ok_and(|status| status.active || status.activating)
            {
                let _ = node.reset_failed(&app_name);
                restarted = node.restart_unit(&app_name).is_ok();
            }
        }
    }
    reconcile_in_background(api);
    api.notify_state();
    Ok(restarted)
}
