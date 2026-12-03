use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::{require_page, require_page_csrf};
use crate::transport::{Request, Response};
const LOG_LINES: usize = 25;

/// Whether the viewer may operate on the app, which gates log visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanOperate {
    Yes,
    No,
}

pub struct DetailView {
    pub row: crate::views::apps::AppRow,
    pub backup_label: String,
    pub logs: Vec<crate::runtime::logs::LogLine>,
    pub logs_visible: bool,
}

impl std::fmt::Debug for DetailView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Log bodies are secrets-adjacent noise; the count is what debugging needs.
        f.debug_struct("DetailView")
            .field("row_name", &self.row.name)
            .field("backup_label", &self.backup_label)
            .field("log_count", &self.logs.len())
            .field("logs_visible", &self.logs_visible)
            .finish()
    }
}

impl DetailView {
    pub fn load(api: &Api, name: &str, can_operate: CanOperate) -> Option<Self> {
        let show_logs = matches!(can_operate, CanOperate::Yes);
        let raw = api.repo().and_then(|repo| repo.read()).ok()?;
        let apps = platform_domain::parse(&raw).ok()?;
        let app = apps.iter().find(|app| app.name.as_str() == name)?;
        let state = api.store.load(&api.state_path()).unwrap_or_default();
        let lastgood = api.install_dirs().lastgood;
        let logs = if show_logs {
            crate::runtime::logs::recent(&app.name, LOG_LINES).unwrap_or_default()
        } else {
            Vec::new()
        };
        Some(DetailView {
            row: crate::views::apps::app_row(
                app,
                state.workloads.get(name),
                &lastgood,
                &api.config.dns.suffix,
            ),
            backup_label: app
                .backup
                .as_ref()
                .map_or_default(|backup| format!("Hour {}:00, keep {}", backup.hour, backup.keep)),
            logs,
            logs_visible: show_logs,
        })
    }

    pub fn to_json(&self) -> String {
        let row = &self.row;
        serde_json::json!({
            "name": row.name,
            "kind": row.kind,
            "lifecycle": row.lifecycle,
            "detail": row.detail,
            "remedy": row.remedy,
            "port": row.port,
            "url": row.url,
            "deployment": row.deployment,
            "image": row.image,
            "has_backup": row.has_backup,
            "backup_label": self.backup_label,
            "has_lastgood": row.has_lastgood,
            "logs_visible": self.logs_visible,
            "logs": self.logs,
        })
        .to_string()
    }
}

pub fn detail(api: &Api, request: &Request, _name: &str) -> Response {
    let _viewer = match require_page(api, request, Role::Viewer) {
        Ok(current) => current,
        Err(response) => return response,
    };
    crate::handler::spa_shell()
}

pub fn logs(api: &Api, request: &Request, name: &str) -> Response {
    let _current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let Ok(name) = platform_domain::Name::new(name) else {
        return Response::error(400, "invalid app name");
    };
    let lines = crate::runtime::logs::recent(&name, LOG_LINES).unwrap_or_default();
    Response::json(200, serde_json::json!({ "logs": lines }).to_string())
}
