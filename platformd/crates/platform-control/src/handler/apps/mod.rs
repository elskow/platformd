use crate::appform::AppForm;
use crate::context::Api;
use crate::context::Session;
use crate::form::{violation_code, violation_field, FormErrors};
use crate::handler::{nav_for, operator, operator_csrf, verify_csrf, viewer};
use crate::transport::{Request, Response};
use crate::views::Nav;
use crate::views::{list_rows, AppFormPage, AppsPage};
use askama::Template;
use platform_core::{remove_app, render, upsert, App};
use platform_runtime::repo::{write_yaml, Repo};

mod error;
mod page;
pub use error::EditError;
pub use page::{delete_confirm, edit_form, env_page, new_form, page};
mod write;
pub use write::{create, delete, env_save, update};
pub(crate) mod validate;
pub use validate::validate;

pub(crate) fn render_list(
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

fn mutate(
    api: &Api,
    request: &Request,
    f: impl FnOnce(&Api, &Session, AppForm, &str) -> Result<String, EditError>,
) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let form = form_from_request(request);
    let nav = nav_for(&current, "apps");
    let repo = match Repo::open(&api.config, &api.home) {
        Ok(repo) => repo,
        Err(e) => {
            return edit_error_page(
                form,
                "/apps/create".into(),
                nav,
                EditError::Invalid(FormErrors::global(e.to_string())),
                &api.config.dns.suffix,
            )
        }
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(e) => {
            return edit_error_page(
                form,
                "/apps/create".into(),
                nav,
                EditError::Invalid(FormErrors::global(repo_read_error(&e))),
                &api.config.dns.suffix,
            )
        }
    };
    match f(api, &current, form.clone(), &raw) {
        Ok(notice) => render_list(api, &current, Some(notice), None, nav),
        Err(error) => edit_error_page(
            form,
            crate::urls::APPS_CREATE.into(),
            nav,
            error,
            &api.config.dns.suffix,
        ),
    }
}

pub(crate) fn repo_read_error(error: &platform_runtime::repo::RepoError) -> String {
    if let platform_runtime::repo::RepoError::Io { path, source } = error {
        if source.kind() == std::io::ErrorKind::NotFound {
            return format!(
                "{} is missing; create it with `apps: []` or set [git] repo_url",
                path.display()
            );
        }
    }
    error.to_string()
}

fn edit_error_page(
    form: AppForm,
    action: String,
    nav: Nav,
    error: EditError,
    domain: &str,
) -> Response {
    let mut page = AppFormPage::new(nav, form, action, domain);
    match error {
        EditError::Invalid(errors) => {
            let mut fields = errors.into_map();
            if let Some(form_error) = fields.remove("form") {
                page = page.with_error(form_error);
            }
            page = page.with_field_errors(fields);
        }
        other => page = page.with_error(other.to_string()),
    }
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
    platform_core::parse(raw).map_err(|e| EditError::Invalid(FormErrors::global(e.to_string())))
}

pub(crate) fn write_commit(
    repo: &Repo,
    apps: &[App],
    message: &str,
    budget_mib: u32,
) -> Result<(), EditError> {
    platform_core::validate_with(apps.to_vec(), budget_mib).map_err(|e| {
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

pub(crate) fn reconcile_and_report(api: &Api) -> Result<String, EditError> {
    match crate::reconcile::commands::tick_now(&api.config, &api.home) {
        Ok(summary) => match summary.outcome_message() {
            Ok(notice) => Ok(notice),
            Err(error) => Err(EditError::Apply(error)),
        },
        Err(e) => Err(EditError::Apply(e.to_string())),
    }
}

pub(crate) fn audit_record(
    api: &Api,
    actor: &str,
    action: &str,
    subject: &str,
    detail: Option<&str>,
) {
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

pub(crate) fn respond_html<T: askama::Template>(page: T) -> Response {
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
