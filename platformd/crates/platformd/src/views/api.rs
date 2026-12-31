use crate::runtime::projects::{BuildRecord, BuildState, Fleet, ProjectState, Projects};
use crate::runtime::workloads::health::deployment_status;
use crate::runtime::workloads::State;
use crate::views::apps::{app_row, AppRow};
use platform_domain::{ComponentOverrides, Limits, QuotaDefaults};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct ProjectSummary {
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub state: ProjectState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluated_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub quota_mib: u32,
    pub quota_apps: usize,
    pub components: BTreeMap<String, ComponentOverrides>,
    pub build: Option<BuildRecord>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct QuotaView {
    pub mib: u32,
    pub apps: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct FleetLimitsView {
    pub budget_mib: u32,
    pub max_apps: usize,
    pub enforce_limits: bool,
    pub scale_to_zero: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct DeploymentCard {
    pub name: String,
    pub state: &'static str,
    pub running: usize,
    pub healthy: usize,
    pub total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectSummary>,
    pub members: Vec<AppRow>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub(crate) struct ConsoleView {
    pub deployments: Vec<DeploymentCard>,
    pub ungrouped: Vec<AppRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limits: Option<FleetLimitsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_headroom: Option<QuotaView>,
}

impl ConsoleView {
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self).expect("console view holds only serializable fields")
    }
}

fn project_summary(
    source: &platform_domain::ProjectSource,
    fleet: &Fleet,
    projects: &Projects,
    defaults: QuotaDefaults,
) -> ProjectSummary {
    let snapshot = projects.view_snapshot(&source.name);
    let status = snapshot.status;
    let cached = snapshot.cached;
    let proj_state = ProjectState::of(&status, cached.as_deref(), &fleet.stale, &source.name);
    let commit = status
        .commit
        .clone()
        .or_else(|| cached.as_ref().map(|item| item.commit.clone()));
    let evaluated_at = status
        .evaluated_at
        .or_else(|| cached.as_ref().map(|item| item.evaluated_at));
    let quota = source.quota(defaults);
    let build = (snapshot.build.state != BuildState::Idle).then_some(snapshot.build);
    ProjectSummary {
        repo: source.repo.to_string(),
        branch: source.branch.clone(),
        path: source.path.clone(),
        state: proj_state,
        commit,
        evaluated_at,
        last_error: status.last_error,
        quota_mib: quota.mib,
        quota_apps: quota.apps,
        components: source.components.clone(),
        build,
    }
}

pub(crate) fn view_apps(
    fleet: &Fleet,
    projects: &Projects,
    state: &State,
    suffix: &str,
    limits: Limits,
    defaults: QuotaDefaults,
    sleep: crate::runtime::policy::SleepPolicy,
) -> ConsoleView {
    let mut view = ConsoleView::default();
    let mut members: BTreeMap<String, Vec<AppRow>> = BTreeMap::default();
    let mut projects_by_name: BTreeMap<String, ProjectSummary> = BTreeMap::default();

    for source in &fleet.projects {
        let name = source.name.to_string();
        members.entry(name.clone()).or_default();
        projects_by_name.insert(name, project_summary(source, fleet, projects, defaults));
    }

    for app in &fleet.apps {
        let origin = fleet
            .origins
            .get(&app.name)
            .cloned()
            .unwrap_or(crate::runtime::projects::Origin::Local);
        let row = app_row(
            app,
            state.workloads.get(app.name.as_str()),
            false,
            suffix,
            &origin,
            &fleet.routes,
        );
        match row.deployment.clone() {
            Some(deployment) => members.entry(deployment).or_default().push(row),
            None => view.ungrouped.push(row),
        }
    }

    view.deployments = members
        .into_iter()
        .map(|(name, members)| {
            let project = projects_by_name.remove(&name);
            let status = deployment_status(
                name.clone(),
                &members
                    .iter()
                    .map(|row| (row.lifecycle, row.kind))
                    .collect::<Vec<_>>(),
            );
            let card_state = if members.is_empty() {
                if let Some(summary) = &project {
                    match summary.state {
                        ProjectState::Error => "failed",
                        ProjectState::Pending => "waking",
                        _ => status.state.as_str(),
                    }
                } else {
                    status.state.as_str()
                }
            } else {
                status.state.as_str()
            };
            DeploymentCard {
                name,
                state: card_state,
                running: status.running,
                healthy: status.healthy,
                total: status.total,
                project,
                members,
            }
        })
        .collect();

    let reserved = platform_domain::reserve(&fleet.projects, defaults);
    view.limits = Some(FleetLimitsView {
        budget_mib: limits.budget_mib,
        max_apps: limits.max_apps.get(),
        enforce_limits: limits.enforce_limits,
        scale_to_zero: sleep.enabled,
    });
    view.local_headroom = Some(QuotaView {
        mib: limits.budget_mib.saturating_sub(reserved.mib),
        apps: limits.max_apps.get().saturating_sub(reserved.apps),
    });
    view
}
