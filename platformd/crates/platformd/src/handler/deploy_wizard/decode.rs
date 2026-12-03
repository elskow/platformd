use crate::appform::{AppForm, VolumeForm};
use crate::transport::Request;

pub(crate) const BATCH_CAP: usize = 8;

pub struct SubmittedRow {
    pub index: usize,
    pub preset: String,
    pub form: AppForm,
    pub env_text: String,
}

impl std::fmt::Debug for SubmittedRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // `env_text` is the body of the app's env file, which carries secrets.
        f.debug_struct("SubmittedRow")
            .field("index", &self.index)
            .field("preset", &self.preset)
            .field("form", &self.form)
            .field("env_text", &"<redacted>")
            .finish()
    }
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
