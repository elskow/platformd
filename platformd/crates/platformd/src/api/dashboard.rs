use askama::Template;

#[derive(Debug, Clone, Default)]
pub struct Nav {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
}

impl Nav {
    pub fn for_account(account: &crate::auth::Account, csrf: String, active: &'static str) -> Self {
        let initial = account
            .username
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_default();
        Nav {
            viewer: Some(account.username.clone()),
            viewer_initial: initial,
            csrf,
            active,
            can_administer: account.can_administer_users(),
            can_audit: account.can_administer_users(),
            can_operate: account.can_operate(),
        }
    }
}

#[derive(Template)]
#[template(path = "dashboard.html")]
pub struct Dashboard {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub generation: u64,
    pub refresh_secs: u64,
    pub workloads: Vec<WorkloadRow>,
    pub notice: Option<String>,
    pub error: Option<String>,
}

impl Dashboard {
    pub fn build(
        nav: Nav,
        state: &crate::state::State,
        lastgood: &std::path::Path,
        can_operate: bool,
        notice: Option<String>,
        error: Option<String>,
    ) -> Self {
        Dashboard {
            viewer: nav.viewer,
            viewer_initial: nav.viewer_initial,
            csrf: nav.csrf,
            active: nav.active,
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate,
            generation: state.generation,
            refresh_secs: crate::api::dashboard::REFRESH_SECS,
            workloads: rows(state, lastgood),
            notice,
            error,
        }
    }
}

pub const REFRESH_SECS: u64 = 5;

pub struct WorkloadRow {
    pub name: String,
    pub lifecycle: &'static str,
    pub port: u16,
    pub since: String,
    pub remedy: String,
    pub has_lastgood: bool,
}

fn rows(state: &crate::state::State, lastgood: &std::path::Path) -> Vec<WorkloadRow> {
    state
        .workloads
        .iter()
        .map(|(name, workload)| WorkloadRow {
            name: name.clone(),
            lifecycle: workload.lifecycle.as_str(),
            port: workload.port,
            since: format_age(workload.since),
            remedy: remedy_for(name, workload).unwrap_or_default(),
            has_lastgood: lastgood.join(name).is_dir(),
        })
        .collect()
}

fn remedy_for(name: &str, workload: &crate::state::WorkloadState) -> Option<String> {
    match workload.lifecycle {
        crate::state::Lifecycle::Unconfigured => Some(match &workload.missing_env_file {
            Some(detail) => format!("{detail} — then retry {name}"),
            None => format!("env file missing — then retry {name}"),
        }),
        crate::state::Lifecycle::Failed => Some(format!("check logs, then retry {name}")),
        _ => None,
    }
}

fn format_age(since: u64) -> String {
    let now = crate::unix_now();
    let age = now.saturating_sub(since);
    match age {
        0..=59 => format!("{age}s ago"),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}
