use askama::Template;
use std::collections::BTreeMap;

use crate::form::FormErrors;
use crate::views::Nav;

pub const MAX_VOLUMES: usize = 4;

#[derive(Template)]
#[template(path = "apps.html")]
pub struct AppsPage {
    pub nav: Nav,
    pub groups: Vec<AppGroup>,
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

pub struct AppGroup {
    pub name: String,
    pub rows: Vec<AppListRow>,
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
    pub profiles: Vec<crate::appform::ProfileOption>,
    pub kinds: Vec<String>,
    pub healths: Vec<String>,
    pub error: Option<String>,
    pub field_errors: BTreeMap<String, String>,
    pub logs: Vec<platform_runtime::logs::LogLine>,
    pub env_text: String,
    pub domain: String,
    pub csrf: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub active: &'static str,
}

impl AppFormPage {
    pub fn new(nav: Nav, form: crate::appform::AppForm, action: String, domain: &str) -> Self {
        AppFormPage {
            profiles: platform_core::Profile::ALL
                .iter()
                .map(|profile| crate::appform::ProfileOption {
                    label: profile.label().to_string(),
                    floor: profile.mem_floor_mib(),
                })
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
            title: "Add a component".into(),
            action,
            delete_action: String::new(),
            is_new: true,
            form,
            error: None,
            field_errors: BTreeMap::new(),
            logs: Vec::new(),
            env_text: String::new(),
            domain: domain.to_string(),
        }
    }

    pub fn edit(
        nav: Nav,
        form: crate::appform::AppForm,
        action: String,
        delete_action: String,
        domain: &str,
    ) -> Self {
        AppFormPage {
            profiles: platform_core::Profile::ALL
                .iter()
                .map(|profile| crate::appform::ProfileOption {
                    label: profile.label().to_string(),
                    floor: profile.mem_floor_mib(),
                })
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
            field_errors: BTreeMap::new(),
            logs: Vec::new(),
            env_text: String::new(),
            domain: domain.to_string(),
        }
    }

    pub fn with_error(mut self, message: String) -> Self {
        self.error = Some(message);
        self
    }

    pub fn with_field_errors(mut self, field_errors: BTreeMap<String, String>) -> Self {
        self.field_errors = field_errors;
        self
    }

    pub fn with_logs(mut self, logs: Vec<platform_runtime::logs::LogLine>) -> Self {
        self.logs = logs;
        self
    }

    pub fn with_env(mut self, env_text: String) -> Self {
        self.env_text = env_text;
        self
    }
}

pub fn list_groups(raw: &str, dns_suffix: &str) -> Result<Vec<AppGroup>, FormErrors> {
    let apps = platform_core::parse(raw).map_err(|e| FormErrors::global(e.to_string()))?;
    let mut grouped: BTreeMap<String, Vec<AppListRow>> = BTreeMap::new();
    let mut ungrouped = Vec::new();
    for app in apps {
        let deployment = app.deployment.as_ref().map(ToString::to_string);
        let row = AppListRow {
            public_url: format!("https://{}.{dns_suffix}", app.name),
            name: app.name.to_string(),
            profile: app.profile.label().to_string(),
            port: app.port.get().to_string(),
            image: app.image.as_str().to_string(),
            has_backup: app.backup.is_some(),
        };
        match deployment {
            Some(deployment) => grouped.entry(deployment).or_default().push(row),
            None => ungrouped.push(row),
        }
    }
    let mut groups: Vec<AppGroup> = grouped
        .into_iter()
        .map(|(name, rows)| AppGroup { name, rows })
        .collect();
    if !ungrouped.is_empty() {
        groups.push(AppGroup {
            name: String::new(),
            rows: ungrouped,
        });
    }
    Ok(groups)
}
