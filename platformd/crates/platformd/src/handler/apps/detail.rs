use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page;
use crate::transport::{Request, Response};
const LOG_LINES: usize = 100;
const MAX_LOG_LINES: usize = 500;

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
    pub required_env: Vec<String>,
    pub missing_env: Vec<String>,
    pub project: Option<String>,
}

impl std::fmt::Debug for DetailView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DetailView")
            .field("row_name", &self.row.name)
            .field("backup_label", &self.backup_label)
            .field("log_count", &self.logs.len())
            .field("logs_visible", &self.logs_visible)
            .field("required_env", &self.required_env)
            .field("missing_env", &self.missing_env)
            .field("project", &self.project)
            .finish()
    }
}

impl DetailView {
    pub fn load(api: &Api, name: &str, can_operate: CanOperate) -> Option<Self> {
        Self::load_with_lines(api, name, can_operate, LOG_LINES)
    }

    pub fn load_with_lines(
        api: &Api,
        name: &str,
        can_operate: CanOperate,
        lines: usize,
    ) -> Option<Self> {
        let clamped_lines = lines.clamp(1, MAX_LOG_LINES);
        let show_logs = matches!(can_operate, CanOperate::Yes);
        let fleet = api.fleet().ok()?;
        let app = fleet.apps.iter().find(|app| app.name.as_str() == name)?;
        let state = match api.store.load_shared(api.state_path_ref()) {
            Ok(state) => state,
            Err(_) => std::sync::Arc::new(crate::runtime::workloads::State::default()),
        };
        let dirs = api.install_dirs();
        let has_lastgood = crate::runtime::install::has_lastgood(&dirs, &app.name);
        let logs = if show_logs {
            crate::runtime::logs::recent(&app.name, clamped_lines).unwrap_or_default()
        } else {
            Vec::new()
        };
        let origin = fleet
            .origins
            .get(&app.name)
            .cloned()
            .unwrap_or(crate::runtime::projects::Origin::Local);
        let content = crate::runtime::envfiles::read(&api.env_root(), app.name.as_str());
        let missing_env = absent_env(&content, &app.required_env);
        let project = match &origin {
            crate::runtime::projects::Origin::Project(project) => Some(project.clone()),
            crate::runtime::projects::Origin::Local => None,
        };
        let suffix = api.config().dns.suffix;
        let mut row = crate::views::apps::app_row(
            app,
            state.workloads.get(name),
            has_lastgood,
            &suffix,
            &origin,
            &fleet.routes,
        );
        if matches!(
            row.lifecycle,
            crate::runtime::workloads::Lifecycle::Running
                | crate::runtime::workloads::Lifecycle::Frozen
        ) {
            row.memory_mib = crate::runtime::metrics::workload_memory_mib(name);
        }
        row.oom_kills = crate::runtime::metrics::workload_oom_kills(name);
        Some(DetailView {
            row,
            backup_label: app
                .backup
                .as_ref()
                .map_or_default(|backup| format!("Hour {}:00, keep {}", backup.hour, backup.keep)),
            logs,
            logs_visible: show_logs,
            required_env: app.required_env.clone(),
            missing_env,
            project,
        })
    }

    pub fn to_json(&self) -> String {
        let row = &self.row;
        let body = serde_json::json!({
            "name": row.name,
            "kind": row.kind,
            "lifecycle": row.lifecycle,
            "detail": row.detail,
            "remedy": row.remedy,
            "port": row.port,
            "mem_limit_mib": row.mem_limit_mib,
            "memory_mib": row.memory_mib,
            "oom_kills": row.oom_kills,
            "url": row.url,
            "routed": row.routed,
            "route_host": row.route_host,
            "deployment": row.deployment,
            "origin": row.origin,
            "project": self.project,
            "required_env": self.required_env,
            "missing_env": self.missing_env,
            "image": row.image,
            "has_backup": row.has_backup,
            "backup_label": self.backup_label,
            "has_lastgood": row.has_lastgood,
            "logs_visible": self.logs_visible,
            "logs": self.logs,
        });
        body.to_string()
    }
}

fn absent_env(content: &str, declared: &[String]) -> Vec<String> {
    let present: std::collections::BTreeSet<&str> = content
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            line.split_once('=')
                .map(|(key, _)| key.trim())
                .filter(|key| !key.is_empty())
        })
        .collect();
    declared
        .iter()
        .filter(|name| !present.contains(name.as_str()))
        .cloned()
        .collect()
}

pub fn logs(api: &Api, request: &Request, name: &str) -> Response {
    let _current = match require_page(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let Ok(name) = platform_domain::Name::new(name) else {
        return Response::error(400, "invalid app name");
    };
    let lines = crate::runtime::logs::recent(&name, LOG_LINES).unwrap_or_default();
    Response::json(200, serde_json::json!({ "logs": lines }).to_string())
}
