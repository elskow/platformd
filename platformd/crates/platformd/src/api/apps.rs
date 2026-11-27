//! Handlers for the console's app management pages.
//!
//! Every mutation rewrites `apps.yaml` in the deployment repo and commits it;
//! the reconciler applies it on the next poll or via "Reconcile now".

use std::path::Path;

use crate::api::apps_view::{env_file_path, list_rows, AppFormPage, AppsPage};
use crate::api::dashboard::Nav;
use crate::api::Api;
use crate::appform::{
    remove_named, render_yaml, replace_or_insert, AppForm, YamlApp, YamlDocument,
};
use crate::auth::Role;
use crate::http::auth::Session;
use crate::http::auth::{nav_for, require_page, verify_csrf};
use crate::http::server::{Request, Response};
use crate::repo::{write_yaml, Repo};
use askama::Template;

const ENV_MODE: u32 = 0o600;

pub fn page(api: &Api, request: &Request) -> Response {
    let current = match require_page(api, request, Role::Viewer) {
        Ok(session) => session,
        Err(response) => return response,
    };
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

fn render_list(
    api: &Api,
    _current: &Session,
    notice: Option<String>,
    error: Option<String>,
    nav: Nav,
) -> Response {
    let raw = Repo::open(&api.config, &api.home)
        .and_then(|repo| repo.read())
        .unwrap_or_default();
    let apps = list_rows(&raw, &api.config.dns.suffix).unwrap_or_default();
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
        repo_commit: Repo::open(&api.config, &api.home)
            .map(|repo| repo.head())
            .unwrap_or_default(),
        notice,
        error,
    };
    respond_html(page)
}

pub fn new_form(api: &Api, request: &Request) -> Response {
    let current = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
    let page = AppFormPage::new(
        nav_for(&current, "apps"),
        AppForm::blank(),
        "/apps/create".into(),
    );
    respond_html(page)
}

pub fn create(api: &Api, request: &Request) -> Response {
    mutate(api, request, |api, current, form, _raw| {
        let app = form.to_yaml_app()?;
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
        if apps.iter().any(|a| a.name == app.name) {
            return Err(format!("{} already exists; edit it instead", app.name));
        }
        apps.push(app.clone());
        write_commit(&repo, &apps, &format!("add {}", app.name))?;
        audit_record(
            api,
            &current.account.username,
            "declared app",
            &app.name,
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

pub fn edit_form(api: &Api, request: &Request, name: &str) -> Response {
    let current = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
    with_repo_yaml(api, &current, |raw, nav| {
        let mut apps = match parse_apps(raw) {
            Ok(apps) => apps,
            Err(e) => {
                return AppFormPage::new(nav, AppForm::blank(), "/apps/create".into()).with_error(e)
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

pub fn update(api: &Api, request: &Request, name: &str) -> Response {
    mutate(api, request, |api, current, form, _raw| {
        let app = form.to_yaml_app()?;
        if app.name != name {
            return Err(format!(
                "renaming {name} to {} is not supported; delete and recreate instead",
                app.name
            ));
        }
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
        if !apps.iter().any(|a| a.name == name) {
            return Err(format!("{name} is not declared"));
        }
        replace_or_insert(&mut apps, app.clone());
        write_commit(&repo, &apps, &format!("update {name}"))?;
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
        if platform_core::Name::new(name).is_err() {
            return Err(format!("invalid workload name {name:?}"));
        }
        let repo = Repo::open(&api.config, &api.home).map_err(|e| e.to_string())?;
        let raw = repo.read().map_err(|e| e.to_string())?;
        let mut apps = parse_apps(&raw)?;
        if apps.len() == 1 && apps[0].name == name {
            return Err("refusing to remove the last workload".into());
        }
        if !remove_named(&mut apps, name) {
            return Err(format!("{name} is not declared"));
        }
        write_commit(&repo, &apps, &format!("remove {name}"))?;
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

pub fn env_page(api: &Api, request: &Request, name: &str) -> Response {
    let current = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
    let path = env_file_path(&api.home, &api.config, name);
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    let page = EnvFormPage::build(nav_for(&current, "apps"), name, &content, None);
    respond_html(page)
}

pub fn env_save(api: &Api, request: &Request, name: &str) -> Response {
    let current = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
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

fn set_mode_0600(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(ENV_MODE))
}

fn mutate(
    api: &Api,
    request: &Request,
    f: impl FnOnce(&Api, &Session, AppForm, &str) -> Result<String, String>,
) -> Response {
    let current = match require_page(api, request, Role::Operator) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &current) {
        return response;
    }
    let form = AppForm {
        name: request.form("name").unwrap_or_default(),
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
    };
    let nav = nav_for(&current, "apps");
    let repo = match Repo::open(&api.config, &api.home) {
        Ok(repo) => repo,
        Err(e) => return edit_error_page(form, "/apps/create".into(), nav, e.to_string()),
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(e) => return edit_error_page(form, "/apps/create".into(), nav, e.to_string()),
    };
    match f(api, &current, form.clone(), &raw) {
        Ok(notice) => render_list(api, &current, Some(notice), None, nav),
        Err(message) => edit_error_page(form, "/apps/create".into(), nav, message),
    }
}

fn edit_error_page(form: AppForm, action: String, nav: Nav, message: String) -> Response {
    let page = AppFormPage::new(nav, form, action).with_error(message);
    respond_html(page)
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

fn parse_apps(raw: &str) -> Result<Vec<YamlApp>, String> {
    let document: YamlDocument = serde_yaml::from_str(raw).map_err(|e| e.to_string())?;
    Ok(document.apps)
}

fn write_commit(repo: &Repo, apps: &[YamlApp], message: &str) -> Result<(), String> {
    write_yaml(repo, &render_yaml(apps)).map_err(|e| e.to_string())?;
    repo.commit(message).map_err(|e| e.to_string())?;
    Ok(())
}

fn reconcile_and_report(api: &Api) -> Result<String, String> {
    match crate::admin::reconcile_now(&api.config, &api.home) {
        Ok(summary) => match summary.outcome_message() {
            Ok(notice) => Ok(notice),
            Err(error) => Err(error),
        },
        Err(e) => Err(e.to_string()),
    }
}

fn audit_record(api: &Api, actor: &str, action: &str, subject: &str, detail: Option<&str>) {
    let mut guard = match api.auth.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    guard
        .audit
        .record(actor, action, Some(subject), detail, crate::unix_now());
    let audit_path = api.home.join(&api.config.paths.audit);
    if let Err(e) = guard.audit.store(&audit_path) {
        eprintln!("platformd: cannot store audit log: {e}");
    }
}

fn with_repo_yaml(
    api: &Api,
    current: &Session,
    f: impl FnOnce(&str, Nav) -> AppFormPage,
) -> Response {
    let nav = nav_for(current, "apps");
    let raw = Repo::open(&api.config, &api.home)
        .and_then(|repo| repo.read())
        .unwrap_or_default();
    let page = f(&raw, nav);
    respond_html(page)
}

fn respond_html<T: askama::Template>(page: T) -> Response {
    match page.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::error(500, &e.to_string()),
    }
}

#[derive(Template)]
#[template(path = "app_env.html")]
pub struct EnvFormPage {
    pub nav: Nav,
    pub name: String,
    pub content: String,
    pub notice: Option<String>,
    pub error: Option<String>,
    pub csrf: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub active: &'static str,
}

impl EnvFormPage {
    pub fn build(nav: Nav, name: &str, content: &str, notice: Option<String>) -> Self {
        EnvFormPage {
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            name: name.to_string(),
            content: content.to_string(),
            notice,
            error: None,
        }
    }
}
