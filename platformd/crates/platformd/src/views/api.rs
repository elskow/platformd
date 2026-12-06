use crate::runtime::workloads::health::deployment_status;
use crate::runtime::workloads::State;
use crate::views::apps::{app_row, AppRow};
use platform_domain::App;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct DeploymentCard {
    pub name: String,
    pub state: &'static str,
    pub running: usize,
    pub healthy: usize,
    pub total: usize,
    pub members: Vec<AppRow>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub(crate) struct ConsoleView {
    pub deployments: Vec<DeploymentCard>,
    pub ungrouped: Vec<AppRow>,
}

impl ConsoleView {
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self).expect("console view holds only serialisable fields")
    }
}

pub(crate) fn view_apps(
    apps: &[App],
    origins: &std::collections::BTreeMap<platform_domain::Name, crate::runtime::projects::Origin>,
    state: &State,
    suffix: &str,
) -> ConsoleView {
    let mut view = ConsoleView::default();
    let mut members: std::collections::BTreeMap<String, Vec<AppRow>> =
        std::collections::BTreeMap::default();

    for app in apps {
        let origin = origins
            .get(&app.name)
            .cloned()
            .unwrap_or(crate::runtime::projects::Origin::Local);
        let row = app_row(
            app,
            state.workloads.get(app.name.as_str()),
            false,
            suffix,
            &origin,
        );
        match row.deployment.clone() {
            Some(deployment) => members.entry(deployment).or_default().push(row),
            None => view.ungrouped.push(row),
        }
    }

    view.deployments = members
        .into_iter()
        .map(|(name, members)| {
            let status = deployment_status(
                name.clone(),
                &members
                    .iter()
                    .map(|row| (row.lifecycle, row.kind))
                    .collect::<Vec<_>>(),
            );
            DeploymentCard {
                name,
                state: status.state.as_str(),
                running: status.running,
                healthy: status.healthy,
                total: status.total,
                members,
            }
        })
        .collect();
    view
}
