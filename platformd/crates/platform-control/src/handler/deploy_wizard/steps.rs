use crate::context::Api;
use crate::handler::apps::respond_html;
use crate::handler::{nav_for, operator_csrf};
use crate::presets::Preset;
use crate::transport::{Request, Response};
use crate::views::deploy::{DeployWizardPage, Step1Page, WizardMember};
use crate::views::Nav;

use super::decode::submitted_rows;
use super::{member_from_row, merged_members, picked_from_rows, preset_options, SubmittedRow};

pub fn pieces(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    if request.form("op").as_deref() == Some("back") {
        let deployment = request
            .form("deployment")
            .unwrap_or_default()
            .trim()
            .to_string();
        let rows = submitted_rows(request, &deployment);
        let picked = picked_from_rows(&rows);
        return respond_html(step_one(
            nav_for(&current, "apps"),
            deployment,
            None,
            picked,
            rows,
            api.config.dns.suffix.clone(),
        ));
    }
    let deployment = request.form("name").unwrap_or_default().trim().to_string();
    let picked = picked_presets_from_forms(request);
    let rows = submitted_rows(request, &deployment);
    let previous = request.form("prev_name").unwrap_or_default();
    match check_name(&deployment) {
        Ok(()) => respond_html(DeployWizardPage::new(
            nav_for(&current, "apps"),
            deployment.clone(),
            merged_members(api, &deployment, &previous, &picked, 0, rows),
            api.config.dns.suffix.clone(),
        )),
        Err(message) => respond_html(step_one(
            nav_for(&current, "apps"),
            deployment,
            Some(message),
            picked,
            rows,
            api.config.dns.suffix.clone(),
        )),
    }
}

pub(super) fn step_one(
    nav: Nav,
    deployment: String,
    error: Option<String>,
    picked: Vec<&'static Preset>,
    carried: Vec<SubmittedRow>,
    domain: String,
) -> Step1Page {
    let carried: Vec<WizardMember> = carried.into_iter().map(member_from_row).collect();
    let page = Step1Page::new(nav, deployment, preset_options(&picked), carried, domain);
    match error {
        Some(message) => page.with_deployment_error(message),
        None => page,
    }
}

pub(super) fn check_name(deployment: &str) -> Result<(), String> {
    if deployment.trim().is_empty() {
        return Err("Give the deployment a name.".to_string());
    }
    if platform_core::Name::new(deployment.to_string()).is_err() {
        return Err("Use lowercase letters, numbers, and dashes (3-32 chars).".to_string());
    }
    Ok(())
}

fn picked_presets_from_forms(request: &Request) -> Vec<&'static Preset> {
    let csv = request.form("services").unwrap_or_default();
    let listed: Vec<&str> = csv.split(',').map(str::trim).collect();
    crate::presets::PRESETS
        .iter()
        .filter(|preset| {
            listed.contains(&preset.id)
                || request.form(&format!("services_{}", preset.id)).is_some()
        })
        .collect()
}
