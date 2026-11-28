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
        Err(e) => render_list(api, &current, None, Some(e), nav_for(&current, "apps")),
    }
}

pub fn new_form(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator(api, request));
    let page = AppFormPage::new(
        nav_for(&current, "apps"),
        AppForm::blank(),
        "/apps/create".into(),
    );
    respond_html(page)
}

pub fn edit_form(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    with_repo_yaml(api, &current, |raw, nav| {
        let mut apps = match parse_apps(raw) {
            Ok(apps) => apps,
            Err(e) => {
                return AppFormPage::new(
                    nav,
                    AppForm::blank(),
                    crate::routes_paths::APPS_CREATE.into(),
                )
                .with_error(e.to_string())
            }
        };
        match apps.iter().position(|a| a.name == name) {
            None => AppFormPage::new(nav, AppForm::blank(), "/apps/create".into())
                .with_error(format!("{name} is not declared")),
            Some(index) => {
                let app = apps.remove(index);
                let form = AppForm::from_yaml_app(app);
                AppFormPage::edit(
                    nav,
                    form,
                    format!("/apps/{name}/update"),
                    format!("/apps/{name}/delete"),
                )
            }
        }
    })
}

pub fn env_page(api: &Api, request: &Request, name: &str) -> Response {
    let current = crate::session!(operator(api, request));
    let path = env_file_path(&api.home, &api.config, name);
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    let page = EnvFormPage::build(nav_for(&current, "apps"), name, &content, None);
    respond_html(page)
}
