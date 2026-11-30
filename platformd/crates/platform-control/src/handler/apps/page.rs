use super::*;

pub fn page(api: &Api, request: &Request) -> Response {
    let current = crate::session!(viewer(api, request));
    let repo = match Repo::open(&api.config, &api.home) {
        Ok(repo) => repo,
        Err(e) => {
            return render_list(
                api,
                &current,
                None,
                Some(e.to_string()),
                Nav::for_account(&current.account, current.csrf.clone(), "apps"),
            )
        }
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(e) => {
            return render_list(
                api,
                &current,
                None,
                Some(e.to_string()),
                nav_for(&current, "apps"),
            )
        }
    };
    match list_rows(&raw, &api.config.dns.suffix) {
        Ok(apps) => {
            let nav = nav_for(&current, "apps");
            let page = AppsPage {
                csrf: nav.csrf.clone(),
                viewer: nav.viewer.clone(),
                viewer_initial: nav.viewer_initial.clone(),
                can_administer: nav.can_administer,
                can_audit: nav.can_audit,
                can_operate: nav.can_operate,
                active: nav.active,
                nav,
                apps,
                repo_commit: repo.head(),
                notice: None,
                error: None,
            };
            respond_html(page)
        }
        Err(e) => render_list(
            api,
            &current,
            None,
            Some(e.to_string()),
            nav_for(&current, "apps"),
        ),
    }
}

pub fn new_form(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator(api, request));
    let page = AppFormPage::new(
        nav_for(&current, "apps"),
        AppForm::blank(),
        "/apps/create".into(),
        &api.config.dns.suffix,
    );
    respond_html(page)
}

pub fn edit_form(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    with_repo_yaml(api, &current, |raw, nav| {
        let apps = match parse_apps(raw) {
            Ok(apps) => apps,
            Err(e) => {
                return AppFormPage::new(
                    nav,
                    AppForm::blank(),
                    crate::urls::APPS_CREATE.into(),
                    &api.config.dns.suffix,
                )
                .with_error(e.to_string())
            }
        };
        match apps.iter().position(|a| a.name.as_str() == name) {
            None => AppFormPage::new(
                nav,
                AppForm::blank(),
                "/apps/create".into(),
                &api.config.dns.suffix,
            )
            .with_error(EditError::NotDeclared(name.to_string()).to_string()),
            Some(index) => {
                let form = AppForm::from_app(&apps[index]);
                AppFormPage::edit(
                    nav,
                    form,
                    format!("/apps/{name}/update"),
                    format!("/apps/{name}/delete"),
                    &api.config.dns.suffix,
                )
                .with_logs(recent_logs(api, name))
                .with_env(platform_runtime::envfiles::read(&api.env_root(), name))
            }
        }
    })
}

fn recent_logs(api: &Api, name: &str) -> Vec<platform_runtime::logs::LogLine> {
    let Ok(state) = api.store.load(&api.state_path()) else {
        return Vec::new();
    };
    let Ok(parsed) = platform_core::Name::new(name) else {
        return Vec::new();
    };
    crate::handler::detail::Detail::find(&state, &parsed)
        .map(|detail| detail.with_logs(25).recent_logs)
        .unwrap_or_default()
}

pub fn env_page(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    if platform_core::Name::new(name).is_err() {
        return Response::error(400, &format!("invalid component name {name:?}"));
    }
    let content = platform_runtime::envfiles::read(&api.env_root(), name);
    let page = EnvFormPage::build(nav_for(&current, "apps"), name, &content, None);
    respond_html(page)
}

pub fn delete_confirm(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    respond_html(crate::views::ConfirmPage::build(
        nav_for(&current, "apps"),
        format!("Delete {name}?"),
        format!("This stops {name}, removes its units and routes, and commits the change."),
        "Delete component".to_string(),
        crate::urls::app_delete(name),
        crate::urls::app_edit(name),
    ))
}
