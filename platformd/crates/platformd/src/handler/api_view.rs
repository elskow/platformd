use serde::Serialize;
use std::path::Path;

use crate::runtime::workloads::{deployments, Lifecycle, State};
use platform_domain::{parse, App, Kind};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct AppRow {
    pub name: String,
    pub kind: &'static str,
    pub lifecycle: &'static str,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    pub detail: String,
    pub remedy: String,
    pub pending: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct DeploymentCard {
    pub name: String,
    pub state: &'static str,
    pub running: usize,
    pub healthy: usize,
    pub total: usize,
    pub members: Vec<AppRow>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub(super) struct ConsoleView {
    pub deployments: Vec<DeploymentCard>,
    pub ungrouped: Vec<AppRow>,
}

impl ConsoleView {
    pub(super) fn to_json(&self) -> String {
        serde_json::to_string(self).expect("console view holds only serialisable fields")
    }
}

pub(super) fn view(
    raw_yaml: &str,
    state: &State,
    suffix: &str,
    lastgood: &Path,
) -> Result<ConsoleView, platform_domain::ParseError> {
    let apps = match parse(raw_yaml) {
        Ok(apps) => apps,
        Err(e) if raw_yaml.trim().is_empty() => {
            let _ = e;
            Vec::new()
        }
        Err(e) => return Err(e),
    };
    Ok(view_apps(&apps, state, suffix, lastgood))
}

pub(super) fn view_apps(
    apps: &[App],
    state: &State,
    suffix: &str,
    lastgood: &Path,
) -> ConsoleView {
    let mut view = ConsoleView::default();
    let mut rollup_input = Vec::new();
    let mut members: std::collections::BTreeMap<String, Vec<AppRow>> =
        std::collections::BTreeMap::default();

    for app in apps {
        let row = row_for(app, state, suffix, lastgood);
        rollup_input.push((
            row.deployment.clone().unwrap_or_default(),
            lifecycle_of(row.lifecycle),
            kind_of(&row),
        ));
        match row.deployment.clone() {
            Some(deployment) => members.entry(deployment).or_default().push(row),
            None => view.ungrouped.push(row),
        }
    }

    let declared: Vec<(String, Lifecycle, Kind)> = rollup_input
        .iter()
        .filter(|(name, _, _)| !name.is_empty())
        .cloned()
        .collect();
    let mut statuses = deployments(declared).into_iter();
    view.deployments = members
        .into_iter()
        .map(|(name, members)| {
            let rollup = statuses.find(|status| status.name == name).map_or_else(
                || fallback_rollup(&members),
                |status| {
                    (
                        status.state.as_str(),
                        status.running,
                        status.healthy,
                        status.total,
                    )
                },
            );
            DeploymentCard {
                name,
                state: rollup.0,
                running: rollup.1,
                healthy: rollup.2,
                total: rollup.3,
                members,
            }
        })
        .collect();
    view
}

fn fallback_rollup(members: &[AppRow]) -> (&'static str, usize, usize, usize) {
    let total = members.len();
    let running = members
        .iter()
        .filter(|row| row.lifecycle == "running")
        .count();
    let state = if total == 0 || running == 0 {
        "stopped"
    } else if running == total {
        "running"
    } else {
        "partial"
    };
    (state, running, running, total)
}

fn row_for(app: &App, state: &State, suffix: &str, lastgood: &Path) -> AppRow {
    let name = app.name.as_str();
    let url = app
        .kind
        .serves_traffic()
        .then(|| format!("https://{name}.{suffix}"));
    let deployment = app.deployment.as_ref().map(|d| d.as_str().to_string());
    if let Some(workload) = state.workloads.get(name) {
        let guidance = crate::guidance::for_workload(workload);
        AppRow {
            name: name.to_string(),
            kind: app.kind.label(),
            lifecycle: workload.lifecycle.as_str(),
            port: workload.port,
            url,
            deployment,
            detail: guidance.detail_text(),
            remedy: guidance.remedy_text(),
            pending: false,
        }
    } else {
        let _ = lastgood;
        AppRow {
            name: name.to_string(),
            kind: app.kind.label(),
            lifecycle: "unconfigured",
            port: app.port.get(),
            url,
            deployment,
            detail: "Waiting for the node to apply this change.".to_string(),
            remedy: String::new(),
            pending: true,
        }
    }
}

fn lifecycle_of(raw: &str) -> Lifecycle {
    match raw {
        "running" => Lifecycle::Running,
        "asleep" => Lifecycle::Asleep,
        "waking" => Lifecycle::Waking,
        "failed" => Lifecycle::Failed,
        "stopped" => Lifecycle::Stopped,
        _ => Lifecycle::Unconfigured,
    }
}

fn kind_of(row: &AppRow) -> Kind {
    match row.kind {
        "service" => Kind::Service,
        "job" => Kind::Job,
        _ => Kind::Web,
    }
}
