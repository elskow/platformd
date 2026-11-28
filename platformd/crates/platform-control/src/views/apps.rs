use askama::Template;
use std::path::Path;

use crate::views::Nav;

pub const MAX_VOLUMES: usize = 4;

#[derive(Template)]
#[template(path = "apps.html")]
pub struct AppsPage {
    pub nav: Nav,
    pub apps: Vec<AppListRow>,
    pub repo_commit: String,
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

pub struct AppListRow {
    pub name: String,
    pub profile: String,
    pub port: String,
    pub image: String,
    pub has_backup: bool,
    pub public_url: String,
}

#[derive(Template)]
#[template(path = "app_form.html")]
pub struct AppFormPage {
    pub nav: Nav,
    pub title: String,
    pub action: String,
    pub delete_action: String,
    pub is_new: bool,
    pub form: crate::appform::AppForm,
    pub volumes: Vec<crate::appform::VolumeForm>,
    pub profiles: Vec<String>,
    pub kinds: Vec<String>,
    pub healths: Vec<String>,
    pub error: Option<String>,
    pub csrf: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub active: &'static str,
}

impl AppFormPage {
    pub fn new(nav: Nav, form: crate::appform::AppForm, action: String) -> Self {
        AppFormPage {
            profiles: platform_core::Profile::ALL
                .iter()
                .map(|p| p.label().to_string())
                .collect(),
            kinds: vec!["web".to_string(), "service".to_string(), "job".to_string()],
            healths: vec!["http".to_string(), "tcp".to_string(), "none".to_string()],
            volumes: form.volumes.clone(),
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            title: "Add a workload".into(),
            action,
            delete_action: String::new(),
            is_new: true,
            form,
            error: None,
        }
    }

    pub fn edit(
        nav: Nav,
        form: crate::appform::AppForm,
        action: String,
        delete_action: String,
    ) -> Self {
        AppFormPage {
            profiles: platform_core::Profile::ALL
                .iter()
                .map(|p| p.label().to_string())
                .collect(),
            kinds: vec!["web".to_string(), "service".to_string(), "job".to_string()],
            healths: vec!["http".to_string(), "tcp".to_string(), "none".to_string()],
            volumes: form.volumes.clone(),
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            title: format!("Edit {}", form.name),
            action,
            delete_action,
            is_new: false,
            form,
            error: None,
        }
    }

    pub fn with_error(mut self, message: String) -> Self {
        self.error = Some(message);
        self
    }
}

pub fn list_rows(raw: &str, dns_suffix: &str) -> Result<Vec<AppListRow>, String> {
    let apps = platform_core::parse(raw).map_err(|e| e.to_string())?;
    Ok(apps
        .into_iter()
        .map(|app| AppListRow {
            public_url: format!("https://{}.{dns_suffix}", app.name),
            name: app.name.to_string(),
            profile: app.profile.label().to_string(),
            port: app.port.get().to_string(),
            image: app.image.as_str().to_string(),
            has_backup: app.backup.is_some(),
        })
        .collect())
}

pub fn env_file_path(
    home: &Path,
    config: &platform_runtime::config::Config,
    name: &str,
) -> std::path::PathBuf {
    home.join(&config.paths.env_files)
        .join(format!("{name}.env"))
}
