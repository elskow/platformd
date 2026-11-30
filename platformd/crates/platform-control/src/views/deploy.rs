use askama::Template;
use std::collections::BTreeMap;

use crate::views::Nav;

pub struct PresetOption {
    pub id: &'static str,
    pub label: &'static str,
    pub port: u16,
    pub checked: bool,
}

pub struct WizardMember {
    pub index: usize,
    pub title: String,
    pub preset: String,
    pub image_hint: String,
    pub form: crate::appform::AppForm,
    pub env_text: String,
    pub errors: BTreeMap<String, String>,
}

impl WizardMember {
    pub fn volume_name(&self, slot: usize) -> &str {
        self.form
            .volumes
            .get(slot)
            .map(|v| v.name.as_str())
            .unwrap_or("")
    }

    pub fn volume_path(&self, slot: usize) -> &str {
        self.form
            .volumes
            .get(slot)
            .map(|v| v.path.as_str())
            .unwrap_or("")
    }
}

#[derive(Template)]
#[template(path = "deploy_wizard.html")]
pub struct DeployWizardPage {
    pub nav: Nav,
    pub deployment: String,
    pub deployment_error: Option<String>,
    pub members: Vec<WizardMember>,
    pub active_tab: usize,
    pub can_add_blank: bool,
    pub no_web: bool,
    pub profiles: Vec<crate::appform::ProfileOption>,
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
    pub domain: String,
}

impl DeployWizardPage {
    pub fn new(nav: Nav, deployment: String, members: Vec<WizardMember>, domain: String) -> Self {
        let blanks = members
            .iter()
            .filter(|member| member.preset.is_empty() && member.index != 0)
            .count();
        DeployWizardPage {
            profiles: platform_core::Profile::ALL
                .iter()
                .map(|profile| crate::appform::ProfileOption {
                    label: profile.label().to_string(),
                    floor: profile.mem_floor_mib(),
                })
                .collect(),
            kinds: vec!["web".to_string(), "service".to_string(), "job".to_string()],
            healths: vec!["http".to_string(), "tcp".to_string(), "none".to_string()],
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            domain,
            deployment,
            deployment_error: None,
            no_web: !members
                .iter()
                .any(|member| member.index == 0 && member.preset.is_empty()),
            members,
            active_tab: 0,
            can_add_blank: blanks < 4,
            error: None,
        }
    }

    pub fn with_error(mut self, message: String) -> Self {
        self.error = Some(message);
        self
    }

    pub fn with_active_tab(mut self, index: usize) -> Self {
        self.active_tab = index;
        self
    }

    pub fn with_field_errors(mut self, problems: BTreeMap<String, String>) -> Self {
        let mut banner = Vec::new();
        let mut first_failure: Option<usize> = None;
        for (key, message) in problems {
            if key == "form" {
                banner.push(message);
            } else if key == "deployment" {
                self.deployment_error = Some(message);
            } else if let Some((index, field)) = split_member_key(&key) {
                match self.members.iter_mut().find(|member| member.index == index) {
                    Some(member) => {
                        member.errors.insert(field.to_string(), message);
                        first_failure = Some(first_failure.map_or(index, |first| first.min(index)));
                    }
                    None => banner.push(message),
                }
            } else {
                banner.push(message);
            }
        }
        if let Some(index) = first_failure {
            self.active_tab = index;
        }
        if !banner.is_empty() {
            self.error = Some(banner.join("; "));
        }
        self
    }
}

fn split_member_key(key: &str) -> Option<(usize, &str)> {
    let rest = key.strip_prefix("members[")?;
    let (index, field) = rest.split_once("].")?;
    Some((index.parse().ok()?, field))
}

#[derive(Template)]
#[template(path = "wizard_step1.html")]
pub struct Step1Page {
    pub nav: Nav,
    pub deployment: String,
    pub deployment_error: Option<String>,
    pub presets: Vec<PresetOption>,
    pub carried: Vec<WizardMember>,
    pub csrf: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub active: &'static str,
    pub domain: String,
}

impl Step1Page {
    pub fn new(
        nav: Nav,
        deployment: String,
        presets: Vec<PresetOption>,
        carried: Vec<WizardMember>,
        domain: String,
    ) -> Self {
        Step1Page {
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            domain,
            deployment,
            deployment_error: None,
            presets,
            carried,
        }
    }

    pub fn with_deployment_error(mut self, message: String) -> Self {
        self.deployment_error = Some(message);
        self
    }
}

#[derive(Template)]
#[template(path = "wizard_review.html")]
pub struct ReviewPage {
    pub nav: Nav,
    pub deployment: String,
    pub members: Vec<platform_core::App>,
    pub carried: Vec<WizardMember>,
    pub csrf: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub active: &'static str,
    pub domain: String,
}

impl ReviewPage {
    pub fn new(
        nav: Nav,
        deployment: String,
        members: Vec<platform_core::App>,
        carried: Vec<WizardMember>,
        domain: String,
    ) -> Self {
        ReviewPage {
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            nav,
            domain,
            deployment,
            members,
            carried,
        }
    }
}
