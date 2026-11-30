use crate::appform::{AppForm, VolumeForm};
use crate::transport::Request;

pub(super) const BATCH_CAP: usize = 8;

pub(crate) struct SubmittedRow {
    pub(crate) index: usize,
    pub(crate) preset: String,
    pub(crate) form: AppForm,
    pub(crate) env_text: String,
}

pub(super) fn submitted_rows(request: &Request, deployment: &str) -> Vec<SubmittedRow> {
    let mut rows = Vec::new();
    for index in 0..BATCH_CAP {
        let prefix = format!("members[{index}]");
        let Some(preset) = request.form(&format!("{prefix}[preset]")) else {
            continue;
        };
        rows.push(SubmittedRow {
            index,
            preset,
            form: gather_form(request, &prefix, deployment),
            env_text: request
                .form(&format!("{prefix}[env_text]"))
                .unwrap_or_default(),
        });
    }
    rows
}

pub(super) fn gather_form(request: &Request, prefix: &str, deployment: &str) -> AppForm {
    let field = |name: &str| {
        request
            .form(&format!("{prefix}[{name}]"))
            .unwrap_or_default()
    };
    let mut volumes = Vec::new();
    for slot in 0..4 {
        let name = request
            .form(&format!("{prefix}[volume_name_{slot}]"))
            .unwrap_or_default();
        let path = request
            .form(&format!("{prefix}[volume_path_{slot}]"))
            .unwrap_or_default();
        if !name.trim().is_empty() || !path.trim().is_empty() {
            volumes.push(VolumeForm { name, path });
        }
    }
    AppForm {
        name: field("name"),
        kind: field("kind"),
        health: field("health"),
        links: field("links"),
        deployment: deployment.to_string(),
        profile: field("profile"),
        image: field("image"),
        port: field("port"),
        mem: field("mem"),
        cpu: field("cpu"),
        idle_timeout: field("idle_timeout"),
        cold_start_budget: field("cold_start_budget"),
        health_path: field("health_path"),
        env_file: request.form(&format!("{prefix}[env_file]")).is_some(),
        volumes,
        backup_hour: field("backup_hour"),
        backup_keep: field("backup_keep"),
    }
}

pub(super) fn row_is_blank(form: &AppForm) -> bool {
    form.name.trim().is_empty()
        && form.image.trim().is_empty()
        && form.port.trim().is_empty()
        && form.links.trim().is_empty()
        && form.health_path.trim().is_empty()
        && form.backup_hour.trim().is_empty()
        && form.backup_keep.trim().is_empty()
        && form.volumes.is_empty()
        && !form.env_file
}
