use crate::context::Api;
use crate::handler::apps::respond_html;
use crate::handler::{nav_for, operator_csrf};
use crate::presets::Preset;
use crate::transport::{Request, Response};
use crate::views::deploy::{DeployWizardPage, ReviewPage, Step1Page, WizardMember};
use crate::views::Nav;

use super::decode::submitted_rows;
use super::{
    check_existing, failed, member_from_row, merged_members, picked_from_rows, preset_options,
    validate_rows, SubmittedRow,
};

pub fn pieces(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    if request.form("remove_web").is_some() {
        return remove_tab(api, request, &current, 0, true);
    }
    if let Some(index) = request
        .form("remove_blank")
        .and_then(|raw| raw.parse::<usize>().ok())
    {
        return remove_tab(api, request, &current, index, false);
    }
    if request.form("op").as_deref() == Some("add-blank") {
        return add_blank(api, request, &current);
    }
    if request.form("op").as_deref() == Some("configure") {
        return configure(api, request, &current);
    }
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

fn add_blank(api: &Api, request: &Request, current: &crate::context::Session) -> Response {
    let deployment = request
        .form("deployment")
        .unwrap_or_default()
        .trim()
        .to_string();
    let rows = submitted_rows(request, &deployment);
    let picked = picked_from_rows(&rows);
    let extra = (blank_count(&rows) + 1).min(4) as u8;
    let members = drop_web_if(
        merged_members(api, &deployment, &deployment, &picked, extra, rows),
        no_web_flag(request),
    );
    let active = members.last().map(|member| member.index).unwrap_or(0);
    respond_html(
        DeployWizardPage::new(
            nav_for(current, "apps"),
            deployment,
            members,
            api.config.dns.suffix.clone(),
        )
        .with_active_tab(active),
    )
}

fn remove_tab(
    api: &Api,
    request: &Request,
    current: &crate::context::Session,
    index: usize,
    allow_web: bool,
) -> Response {
    let deployment = request
        .form("deployment")
        .unwrap_or_default()
        .trim()
        .to_string();
    let mut rows = submitted_rows(request, &deployment);
    let had_web = rows
        .iter()
        .any(|row| row.index == 0 && row.preset.is_empty());
    if rows.len() > 1 {
        rows.retain(|row| {
            !(row.index == index && row.preset.is_empty() && (row.index != 0 || allow_web))
        });
    }
    let picked = picked_from_rows(&rows);
    let extra = blank_count(&rows).min(4) as u8;
    let no_web = no_web_flag(request)
        || (had_web
            && !rows
                .iter()
                .any(|row| row.index == 0 && row.preset.is_empty()));
    let members = drop_web_if(
        merged_members(api, &deployment, &deployment, &picked, extra, rows),
        no_web,
    );
    let active = members
        .get(index.min(members.len().saturating_sub(1)))
        .map(|member| member.index)
        .unwrap_or(0);
    respond_html(
        DeployWizardPage::new(
            nav_for(current, "apps"),
            deployment,
            members,
            api.config.dns.suffix.clone(),
        )
        .with_active_tab(active),
    )
}

fn blank_count(rows: &[SubmittedRow]) -> usize {
    rows.iter()
        .filter(|row| row.preset.is_empty() && row.index != 0)
        .count()
}

fn no_web_flag(request: &Request) -> bool {
    request.form("no_web").as_deref() == Some("1")
}

fn drop_web_if(members: Vec<WizardMember>, no_web: bool) -> Vec<WizardMember> {
    if no_web {
        members
            .into_iter()
            .filter(|member| !(member.index == 0 && member.preset.is_empty()))
            .collect()
    } else {
        members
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

pub fn review(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let nav = nav_for(&current, "apps");
    let (deployment, rows, mut problems, batch) = validate_rows(api, request);
    check_existing(api, &batch, &mut problems);
    if !problems.is_empty() {
        return failed(
            nav,
            deployment,
            rows,
            problems,
            api.config.dns.suffix.clone(),
        );
    }
    let members = batch.into_iter().map(|(_, app)| app).collect();
    let carried = rows.into_iter().map(member_from_row).collect();
    respond_html(ReviewPage::new(
        nav,
        deployment,
        members,
        carried,
        api.config.dns.suffix.clone(),
    ))
}

fn configure(api: &Api, request: &Request, current: &crate::context::Session) -> Response {
    let deployment = request
        .form("deployment")
        .unwrap_or_default()
        .trim()
        .to_string();
    let rows = submitted_rows(request, &deployment);
    let members = rows.into_iter().map(member_from_row).collect();
    respond_html(DeployWizardPage::new(
        nav_for(current, "apps"),
        deployment,
        members,
        api.config.dns.suffix.clone(),
    ))
}
