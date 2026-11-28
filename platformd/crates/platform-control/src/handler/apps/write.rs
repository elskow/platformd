use super::*;

pub fn create(api: &Api, request: &Request) -> Response {
    mutate(api, request, |api, current, form, _raw| {
        let app = form.to_app()?;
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
            "declared app",
            app.name.as_str(),
            None,
        );
        let applied = reconcile_and_report(api);
        Ok(match applied {
            Ok(notice) => format!("Declared {app_name}. {notice}", app_name = app.name),
            Err(error) => format!(
                "Declared {app_name}, but applying it failed: {error}. Fix the cause and use Reconcile now.",
                app_name = app.name
            ),
        })
    })
}

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, |api, current, form, _raw| {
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
        // The form has no env editor; the map comes only from hand edits and
        // must survive a console save.
        app.env = existing.env.clone();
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
                return Err(EditError::Invalid(format!(
                    "invalid workload name {name:?}"
                )))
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
        audit_record(api, &current.account.username, "removed app", name, None);
        let applied = reconcile_and_report(api);
        Ok(match applied {
            Ok(notice) => format!("Removed {name}. {notice}"),
            Err(error) => format!(
                "Removed {name}, but uninstalling it failed: {error}. Use Reconcile now to retry."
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
        return Response::error(400, &format!("invalid workload name {name:?}"));
    }
    let content = request.form("content").unwrap_or_default();
    let path = env_file_path(&api.home, &api.config, name);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&path, content.as_bytes()) {
        return Response::error(500, &format!("cannot write {}: {e}", path.display()));
    }
    if let Err(e) = set_mode_0600(&path) {
        return Response::error(
            500,
            &format!("cannot set mode 0600 on {}: {e}", path.display()),
        );
    }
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
        Some(format!("Saved {}.env with mode 0600.", name)),
    );
    respond_html(page)
}
