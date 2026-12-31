use crate::handler::appform::{AppForm, VolumeForm};
use std::collections::BTreeMap;

pub(crate) const BATCH_CAP: usize = 8;

pub struct SubmittedRow {
    pub index: usize,
    pub form: AppForm,
    pub env_text: String,
}

impl std::fmt::Debug for SubmittedRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubmittedRow")
            .field("index", &self.index)
            .field("form", &self.form)
            .field("env_text", &"<redacted>")
            .finish()
    }
}

pub(super) fn submitted_rows(
    form: &BTreeMap<String, String>,
    deployment: &str,
) -> Vec<SubmittedRow> {
    let mut rows = Vec::new();
    for index in 0..BATCH_CAP {
        let prefix = format!("members[{index}]");
        if !form.contains_key(&format!("{prefix}[name]")) {
            continue;
        }
        rows.push(SubmittedRow {
            index,
            form: gather_form(form, &prefix, deployment),
            env_text: form
                .get(&format!("{prefix}[env_text]"))
                .cloned()
                .unwrap_or_default(),
        });
    }
    rows
}

pub(super) fn gather_form(
    form: &BTreeMap<String, String>,
    prefix: &str,
    deployment: &str,
) -> AppForm {
    let field = |name: &str| {
        form.get(&format!("{prefix}[{name}]"))
            .cloned()
            .unwrap_or_default()
    };
    let mut volumes = Vec::new();
    for slot in 0..4 {
        let name = form
            .get(&format!("{prefix}[volume_name_{slot}]"))
            .cloned()
            .unwrap_or_default();
        let path = form
            .get(&format!("{prefix}[volume_path_{slot}]"))
            .cloned()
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
        image: field("image"),
        port: field("port"),
        command: field("command"),
        mem: field("mem"),
        cpu: field("cpu"),
        idle_timeout: field("idle_timeout"),
        cold_start_budget: field("cold_start_budget"),
        always_on: form
            .get(&format!("{prefix}[always_on]"))
            .is_some_and(|v| matches!(v.as_str(), "true" | "1" | "on")),
        health_path: field("health_path"),
        env_file: form.contains_key(&format!("{prefix}[env_file]")),
        volumes,
        backup_hour: field("backup_hour"),
        backup_keep: field("backup_keep"),
    }
}
