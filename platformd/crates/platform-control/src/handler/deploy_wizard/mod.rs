use crate::appform::AppForm;
use crate::context::Api;
use crate::handler::apps::{
    audit_record, reconcile_and_report, render_list, respond_html, write_commit,
};
use crate::handler::{nav_for, operator, operator_csrf};
use crate::presets::Preset;
use crate::transport::{Request, Response};
use crate::views::deploy::{DeployWizardPage, PresetOption, WizardMember};
use crate::views::Nav;
use platform_core::{App, SOCKET_RANGE};
use platform_runtime::repo::Repo;
use std::collections::{BTreeMap, BTreeSet};

mod decode;
mod validate;
use decode::{row_is_blank, submitted_rows, SubmittedRow};
pub use validate::validate;

const GENERIC_IMAGE_HINT: &str = "registry/app:tag@sha256:…";

pub fn new_form(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator(api, request));
    let deployment = request
        .query_value("name")
        .unwrap_or_default()
        .trim()
        .to_string();
    let picked = picked_presets(request);
    let extra = request
        .query_value("extra")
        .and_then(|raw| raw.parse::<u8>().ok())
        .unwrap_or(0)
        .min(4);
    respond_html(DeployWizardPage::new(
        nav_for(&current, "apps"),
        deployment.clone(),
        preset_options(&picked),
        extra,
        fresh_members(api, &deployment, &picked, extra),
        api.config.dns.suffix.clone(),
    ))
}

pub fn refresh(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let deployment = request.form("name").unwrap_or_default().trim().to_string();
    let previous = request.form("prev_name").unwrap_or_default();
    let picked = picked_presets_from_forms(request);
    let extra = request
        .form("extra")
        .and_then(|raw| raw.parse::<u8>().ok())
        .unwrap_or(0)
        .min(4);
    let rows = submitted_rows(request, &deployment);
    respond_html(DeployWizardPage::new(
        nav_for(&current, "apps"),
        deployment.clone(),
        preset_options(&picked),
        extra,
        merged_members(api, &deployment, &previous, &picked, extra, rows),
        api.config.dns.suffix.clone(),
    ))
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

fn merged_members(
    api: &Api,
    deployment: &str,
    previous: &str,
    picked: &[&Preset],
    extra: u8,
    rows: Vec<SubmittedRow>,
) -> Vec<WizardMember> {
    let mut web_form: Option<(AppForm, String)> = None;
    let mut preset_forms: BTreeMap<String, (AppForm, String)> = BTreeMap::new();
    let mut extra_forms = Vec::new();
    for row in rows {
        if row.preset.is_empty() {
            if row.index == 0 {
                web_form = Some((row.form, row.env_text));
            } else {
                extra_forms.push((row.form, row.env_text));
            }
        } else if crate::presets::find(&row.preset).is_some() {
            preset_forms
                .entry(row.preset.clone())
                .or_insert((row.form, row.env_text));
        } else {
            extra_forms.push((row.form, row.env_text));
        }
    }
    let mut extra_forms = extra_forms.into_iter();
    let mut members = fresh_members(api, deployment, picked, extra);
    let old_links = service_names(previous, picked, extra).join(", ");
    let mut extra_slot = 0u8;
    for member in &mut members {
        let old_default = if member.index == 0 {
            member_name(previous, "web")
        } else if !member.preset.is_empty() {
            match crate::presets::find(&member.preset) {
                Some(preset) => member_name(previous, preset.suffix),
                None => String::new(),
            }
        } else {
            extra_slot += 1;
            member_name(previous, &format!("svc-{extra_slot}"))
        };
        let submitted = if member.index == 0 {
            web_form.take()
        } else if !member.preset.is_empty() {
            preset_forms.remove(&member.preset)
        } else {
            extra_forms.next()
        };
        if let Some((mut form, env_text)) = submitted {
            member.env_text = env_text;
            if form.name.trim().is_empty() || form.name == old_default {
                form.name = member.form.name.clone();
            }
            if member.index == 0 && form.links == old_links {
                form.links = member.form.links.clone();
            }
            member.form = form;
        }
    }
    members
}
fn service_names(deployment: &str, picked: &[&Preset], extra: u8) -> Vec<String> {
    picked
        .iter()
        .map(|preset| member_name(deployment, preset.suffix))
        .chain((1..=extra).map(|slot| member_name(deployment, &format!("svc-{slot}"))))
        .filter(|name| !name.is_empty())
        .collect()
}

pub fn create(api: &Api, request: &Request) -> Response {
    let current = crate::session!(operator_csrf(api, request));
    let nav = nav_for(&current, "apps");
    let deployment = request
        .form("deployment")
        .unwrap_or_default()
        .trim()
        .to_string();
    let rows = submitted_rows(request, &deployment);
    let mut problems = BTreeMap::new();
    if deployment.is_empty() {
        problems.insert(
            "deployment".to_string(),
            "deployment name is required".to_string(),
        );
    } else if platform_core::Name::new(&deployment).is_err() {
        problems.insert(
            "deployment".to_string(),
            format!("deployment {deployment:?} is not a valid name"),
        );
    }
    let mut batch: Vec<(usize, App)> = Vec::new();
    for row in &rows {
        if row_is_blank(&row.form) {
            continue;
        }
        let mut form = row.form.clone();
        if !row.env_text.trim().is_empty() {
            form.env_file = true;
        }
        match form.to_app() {
            Ok(app) => {
                if !row.env_text.trim().is_empty() {
                    if let Err(error) = platform_runtime::envfiles::write(
                        &api.env_root(),
                        app.name.as_str(),
                        &row.env_text,
                    ) {
                        problems.insert(
                            format!("members[{}].env_text", row.index),
                            error.to_string(),
                        );
                        continue;
                    }
                }
                batch.push((row.index, app));
            }
            Err(errors) => {
                for error in errors.0 {
                    problems.insert(
                        format!("members[{}].{}", row.index, error.field),
                        error.message,
                    );
                }
            }
        }
    }
    let repo = match Repo::open(&api.config, &api.home) {
        Ok(repo) => repo,
        Err(error) => {
            problems.insert("form".to_string(), error.to_string());
            return failed(
                nav,
                deployment,
                rows,
                problems,
                api.config.dns.suffix.clone(),
            );
        }
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                crate::handler::apps::repo_read_error(&error),
            );
            return failed(
                nav,
                deployment,
                rows,
                problems,
                api.config.dns.suffix.clone(),
            );
        }
    };
    let mut apps = match platform_core::parse(&raw) {
        Ok(apps) => apps,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                format!("the stored apps.yaml does not parse: {error}"),
            );
            return failed(
                nav,
                deployment,
                rows,
                problems,
                api.config.dns.suffix.clone(),
            );
        }
    };
    reject_batch_collisions(&batch, &apps, &mut problems);
    if batch.is_empty() && problems.is_empty() {
        problems.insert(
            "form".to_string(),
            "Add at least one component to create a deployment".to_string(),
        );
    }
    if !problems.is_empty() {
        return failed(
            nav,
            deployment,
            rows,
            problems,
            api.config.dns.suffix.clone(),
        );
    }
    let names = batch
        .iter()
        .map(|(_, app)| app.name.to_string())
        .collect::<Vec<_>>();
    apps.extend(batch.into_iter().map(|(_, app)| app));
    let commit = format!("add deployment {deployment} ({} components)", names.len());
    if let Err(error) = write_commit(&repo, &apps, &commit, api.config.budget_mib) {
        problems.insert("form".to_string(), error.to_string());
        return failed(
            nav,
            deployment,
            rows,
            problems,
            api.config.dns.suffix.clone(),
        );
    }
    audit_record(
        api,
        &current.account.username,
        "created deployment",
        &deployment,
        Some(&names.join(", ")),
    );
    let notice = match reconcile_and_report(api) {
        Ok(applied) => format!("{commit}. {applied}"),
        Err(error) => format!(
            "{commit}, but applying it failed: {error}. Fix the cause and use Reconcile now."
        ),
    };
    render_list(api, &current, Some(notice), None, nav)
}

fn failed(
    nav: Nav,
    deployment: String,
    rows: Vec<SubmittedRow>,
    problems: BTreeMap<String, String>,
    domain: String,
) -> Response {
    let presets = preset_options(&picked_from_rows(&rows));
    let extra = rows
        .iter()
        .filter(|row| row.preset.is_empty() && row.index != 0)
        .count()
        .min(4) as u8;
    let members = rows.into_iter().map(member_from_row).collect();
    respond_html(
        DeployWizardPage::new(nav, deployment, presets, extra, members, domain)
            .with_field_errors(problems),
    )
}

fn reject_batch_collisions(
    batch: &[(usize, App)],
    existing: &[App],
    problems: &mut BTreeMap<String, String>,
) {
    let mut seen_names = BTreeSet::new();
    let mut seen_ports = BTreeSet::new();
    for (index, app) in batch {
        let name = app.name.as_str();
        if !seen_names.insert(name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} appears twice in this deployment"));
        }
        let port = app.port.get();
        if !seen_ports.insert(port) {
            problems
                .entry(format!("members[{index}].port"))
                .or_insert(format!("port {port} is used twice in this deployment"));
        }
        if existing.iter().any(|other| other.name.as_str() == name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} already exists; edit it instead"));
        }
        if let Some(owner) = existing.iter().find(|other| other.port.get() == port) {
            problems
                .entry(format!("members[{index}].port"))
                .or_insert(format!("port {port} already belongs to {}", owner.name));
        }
    }
}

fn picked_presets(request: &Request) -> Vec<&'static Preset> {
    let mut wanted = BTreeSet::new();
    if let Some(csv) = request.query_value("services") {
        wanted.extend(csv.split(',').map(str::trim).filter(|id| !id.is_empty()));
    }
    for preset in crate::presets::PRESETS {
        if request
            .query_value(&format!("services_{}", preset.id))
            .is_some()
        {
            wanted.insert(preset.id);
        }
    }
    crate::presets::PRESETS
        .iter()
        .filter(|preset| wanted.contains(preset.id))
        .collect()
}

fn picked_from_rows(rows: &[SubmittedRow]) -> Vec<&'static Preset> {
    crate::presets::PRESETS
        .iter()
        .filter(|preset| rows.iter().any(|row| row.preset == preset.id))
        .collect()
}

fn preset_options(picked: &[&Preset]) -> Vec<PresetOption> {
    crate::presets::PRESETS
        .iter()
        .map(|preset| PresetOption {
            id: preset.id,
            label: preset.label,
            port: preset.port,
            checked: picked.iter().any(|active| active.id == preset.id),
        })
        .collect()
}

fn fresh_members(api: &Api, deployment: &str, picked: &[&Preset], extra: u8) -> Vec<WizardMember> {
    let mut members = Vec::new();
    let mut index = 0;
    let mut web = AppForm::blank();
    web.name = member_name(deployment, "web");
    web.deployment = deployment.to_string();
    web.port = suggest_web_port(api);
    web.links = service_names(deployment, picked, extra).join(", ");
    members.push(WizardMember {
        index,
        title: "Web".to_string(),
        preset: String::new(),
        image_hint: GENERIC_IMAGE_HINT.to_string(),
        form: web,
        env_text: String::new(),
        errors: BTreeMap::new(),
    });
    for preset in picked {
        index += 1;
        let mut form = crate::presets::to_form(preset, member_name(deployment, preset.suffix));
        form.deployment = deployment.to_string();
        members.push(WizardMember {
            index,
            title: preset.label.to_string(),
            preset: preset.id.to_string(),
            image_hint: preset.image_hint.to_string(),
            form,
            env_text: preset.env_template.to_string(),
            errors: BTreeMap::new(),
        });
    }
    for slot in 1..=extra {
        index += 1;
        let mut form = AppForm::blank();
        form.kind = "service".to_string();
        form.health = "tcp".to_string();
        form.profile = "generic".to_string();
        form.mem = "128MiB".to_string();
        form.port = String::new();
        form.name = member_name(deployment, &format!("svc-{slot}"));
        form.deployment = deployment.to_string();
        members.push(WizardMember {
            index,
            title: format!("Service {slot}"),
            preset: String::new(),
            image_hint: GENERIC_IMAGE_HINT.to_string(),
            form,
            env_text: String::new(),
            errors: BTreeMap::new(),
        });
    }
    members
}

fn member_from_row(row: SubmittedRow) -> WizardMember {
    let (title, image_hint) = if row.index == 0 && row.preset.is_empty() {
        ("Web".to_string(), GENERIC_IMAGE_HINT.to_string())
    } else if let Some(preset) = crate::presets::find(&row.preset) {
        (preset.label.to_string(), preset.image_hint.to_string())
    } else {
        ("Service".to_string(), GENERIC_IMAGE_HINT.to_string())
    };
    WizardMember {
        index: row.index,
        title,
        preset: row.preset,
        image_hint,
        form: row.form,
        env_text: row.env_text,
        errors: BTreeMap::new(),
    }
}

fn member_name(deployment: &str, suffix: &str) -> String {
    if deployment.is_empty() {
        String::new()
    } else {
        format!("{deployment}-{suffix}")
    }
}

fn suggest_web_port(api: &Api) -> String {
    let mut taken = BTreeSet::new();
    if let Ok(repo) = Repo::open(&api.config, &api.home) {
        if let Ok(raw) = repo.read() {
            if let Ok(apps) = platform_core::parse(&raw) {
                taken.extend(apps.iter().map(|app| app.port.get()));
            }
        }
    }
    let ports_path = api.home.join(&api.config.paths.ports_tbl);
    if let Ok(ports) = platform_runtime::Ports::load(&ports_path) {
        taken.extend(ports.iter().map(|(_, port)| port.get()));
    }
    SOCKET_RANGE
        .clone()
        .find(|port| !taken.contains(port))
        .map(|port| port.to_string())
        .unwrap_or_default()
}
