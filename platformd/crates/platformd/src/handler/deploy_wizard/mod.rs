use crate::context::Api;
use crate::runtime::spec_file::SpecFile;
use platform_domain::App;
use std::collections::{BTreeMap, BTreeSet};

pub mod compose;
mod create;
pub(crate) mod decode;
mod validate;
pub use create::{create, create_deployment, create_deployment_with_routes};
use decode::submitted_rows;
pub use decode::SubmittedRow;
pub(crate) use decode::BATCH_CAP;
pub use validate::validate;

pub(crate) fn check_existing(
    api: &Api,
    deployment: &str,
    batch: &[(usize, App)],
    problems: &mut BTreeMap<String, String>,
) -> Option<(SpecFile, platform_domain::FleetSpec)> {
    let spec = api.spec_file();
    let raw = match spec.read() {
        Ok(raw) => raw,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                crate::handler::apps::spec_read_error(&error),
            );
            return None;
        }
    };
    let fleet = match platform_domain::parse_fleet(&raw) {
        Ok(fleet) => fleet,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                format!("the stored apps.yaml does not parse: {error}"),
            );
            return None;
        }
    };
    let live_apps: Vec<App> = match api.fleet() {
        Ok(merged) => merged.apps.clone(),
        Err(error) => {
            problems.insert(
                "form".to_string(),
                format!("couldn't check the merged fleet: {error}"),
            );
            return None;
        }
    };
    if !deployment.is_empty() {
        let taken = fleet
            .projects
            .iter()
            .any(|project| project.name.as_str() == deployment)
            || live_apps
                .iter()
                .any(|app| app.deployment_name() == Some(deployment));
        if taken {
            problems.entry("deployment".to_string()).or_insert_with(|| {
                format!("Deployment \"{deployment}\" already exists. Choose a different name.")
            });
        }
    }
    reject_batch_collisions(batch, &live_apps, problems);
    if batch.is_empty() && problems.is_empty() {
        problems.insert(
            "form".to_string(),
            "Add at least one app to create a deployment".to_string(),
        );
    }
    Some((spec, fleet))
}

fn reject_batch_collisions(
    batch: &[(usize, App)],
    existing: &[App],
    problems: &mut BTreeMap<String, String>,
) {
    let mut seen_names = BTreeSet::new();
    for (index, app) in batch {
        let name = app.name.as_str();
        if !seen_names.insert(name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} appears twice in this deployment"));
        }
        if existing.iter().any(|other| other.name.as_str() == name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} already exists; edit it instead"));
        }
    }
}
