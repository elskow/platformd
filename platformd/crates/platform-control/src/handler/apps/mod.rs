use std::path::Path;

use crate::appform::AppForm;
use crate::context::Api;
use crate::context::Session;
use crate::handler::{nav_for, operator, operator_csrf, verify_csrf, viewer};
use crate::transport::{Request, Response};
use crate::views::Nav;
use crate::views::{env_file_path, list_rows, AppFormPage, AppsPage};
use askama::Template;
use platform_core::{remove_app, render, upsert, App};
use platform_runtime::repo::{write_yaml, Repo};

mod error;
mod page;
pub use error::EditError;
pub use page::*;
mod write;
pub use write::*;

const ENV_MODE: u32 = 0o600;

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

fn set_mode_0600(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(ENV_MODE))
}

fn mutate(
    api: &Api,
    request: &Request,
    f: impl FnOnce(&Api, &Session, AppForm, &str) -> Result<String, EditError>,
) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let form = AppForm {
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
        Err(message) => edit_error_page(
            form,
            crate::urls::APPS_CREATE.into(),
            nav,
            message.to_string(),
        ),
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

fn parse_apps(raw: &str) -> Result<Vec<App>, EditError> {
    platform_core::parse(raw).map_err(|e| EditError::Invalid(e.to_string()))
}

fn write_commit(
    repo: &Repo,
    apps: &[App],
    message: &str,
    budget_mib: u32,
) -> Result<(), EditError> {
    // The whole document is valid before anything is committed, so the repo
    // never holds a spec the reconciler would reject.
    platform_core::validate_with(apps.to_vec(), budget_mib)
        .map_err(|e| EditError::Invalid(e.to_string()))?;
    write_yaml(repo, &render(apps)).map_err(|e| EditError::Repo(e.to_string()))?;
    repo.commit(message)
        .map_err(|e| EditError::Repo(e.to_string()))?;
    Ok(())
}

fn reconcile_and_report(api: &Api) -> Result<String, EditError> {
    match crate::reconcile::commands::tick_now(&api.config, &api.home) {
        Ok(summary) => match summary.outcome_message() {
            Ok(notice) => Ok(notice),
            Err(error) => Err(EditError::Apply(error)),
        },
        Err(e) => Err(EditError::Apply(e.to_string())),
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
        Err(e) => Response::server_error(e),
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
