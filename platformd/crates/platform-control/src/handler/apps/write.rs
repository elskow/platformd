use super::*;

fn save_env(api: &Api, name: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    platform_runtime::envfiles::write(&api.env_root(), name, text)
        .map(|_| ())
        .map_err(|e| format!("cannot write env file: {e}"))
}

pub fn create(api: &Api, request: &Request) -> Response {
    mutate(api, request, |api, current, mut form, _raw| {
        let env_text = request.form("env_text").unwrap_or_default();
        if !env_text.trim().is_empty() {
            form.env_file = true;
        }
        let app = form.to_app()?;
        save_env(api, app.name.as_str(), &env_text)?;
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
        if apps.iter().any(|a| a.name == app.name) {
            return Err(EditError::AlreadyExists(app.name.to_string()));
        }
        upsert(&mut apps, app.clone());
        write_commit(
            &repo,
            &apps,
            &format!("add {}", app.name),
            api.config.budget_mib,
        )?;
        audit_record(
            api,
            &current.account.username,
            "created component",
            app.name.as_str(),
            None,
        );
        let applied = reconcile_and_report(api);
        Ok(match applied {
            Ok(notice) => format!("Created {app_name}. {notice}", app_name = app.name),
            Err(error) => format!(
                "Created {app_name}, but applying it failed: {error}. Fix the cause and use Reconcile now.",
                app_name = app.name
            ),
        })
    })
}

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, |api, current, mut form, _raw| {
        let env_text = request.form("env_text").unwrap_or_default();
        if !env_text.trim().is_empty() {
            form.env_file = true;
        }
        let mut app = form.to_app()?;
        if app.name.as_str() != name {
            return Err(EditError::RenameUnsupported {
                from: name.to_string(),
                to: app.name.to_string(),
            });
        }
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
        let Some(existing) = apps.iter().find(|a| a.name.as_str() == name) else {
            return Err(EditError::NotDeclared(name.to_string()));
        };
        app.env = existing.env.clone();
        save_env(api, app.name.as_str(), &env_text)?;
        upsert(&mut apps, app.clone());
        write_commit(
            &repo,
            &apps,
            &format!("update {name}"),
            api.config.budget_mib,
        )?;
        audit_record(api, &current.account.username, "updated app", name, None);
        let applied = reconcile_and_report(api);
        Ok(match applied {
            Ok(notice) => format!("Updated {name}. {notice}"),
            Err(error) => format!(
                "Updated {name}, but applying it failed: {error}. Fix the cause and use Reconcile now."
            ),
        })
    })
}

pub fn delete(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, |api, current, _form, _raw| {
        let target = match platform_core::Name::new(name) {
            Ok(target) => target,
            Err(_) => {
                return Err(EditError::Invalid(FormErrors::global(format!(
                    "invalid component name {name:?}"
                ))));
            }
        };
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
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
        audit_record(
            api,
            &current.account.username,
            "deleted component",
            name,
            None,
        );
        let applied = reconcile_and_report(api);
        Ok(match applied {
            Ok(notice) => format!("Deleted {name}. {notice}"),
            Err(error) => format!(
                "Deleted {name}, but uninstalling it failed: {error}. Use Reconcile now to retry."
            ),
        })
    })
}

pub fn env_save(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    if verify_csrf(api, request, &current).is_err() {
        return Response::error(403, "invalid session, try again");
    }
    if platform_core::Name::new(name).is_err() {
        return Response::error(400, &format!("invalid component name {name:?}"));
    }
    let content = request.form("content").unwrap_or_default();
    let path = match platform_runtime::envfiles::write(&api.env_root(), name, &content) {
        Ok(path) => path,
        Err(e) => return Response::error(500, &e.to_string()),
    };
    audit_record(
        api,
        &current.account.username,
        "saved env file",
        name,
        Some(&format!("{}", path.display())),
    );
    let page = EnvFormPage::build(
        nav_for(&current, "apps"),
        name,
        &content,
        Some(format!(
            "Saved {}.env. Only this machine can read it.",
            name
        )),
    );
    respond_html(page)
}
