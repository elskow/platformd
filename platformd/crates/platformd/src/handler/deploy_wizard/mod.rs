use crate::context::Api;
use crate::runtime::repo::Repo;
use platform_domain::App;
use std::collections::{BTreeMap, BTreeSet};

mod create;
pub(crate) mod decode;
mod validate;
pub use create::{create, create_deployment};
use decode::submitted_rows;
pub use decode::SubmittedRow;
pub(crate) use decode::BATCH_CAP;
pub use validate::validate;

pub(crate) fn check_existing(
    api: &Api,
    batch: &[(usize, App)],
    problems: &mut BTreeMap<String, String>,
) -> Option<(Repo, Vec<App>)> {
    let repo = match api.repo() {
        Ok(repo) => repo,
        Err(error) => {
            problems.insert("form".to_string(), error.to_string());
            return None;
        }
    };
    let raw = match repo.read() {
        Ok(raw) => raw,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                crate::handler::apps::repo_read_error(&error),
            );
            return None;
        }
    };
    let apps = match platform_domain::parse(&raw) {
        Ok(apps) => apps,
        Err(error) => {
            problems.insert(
                "form".to_string(),
                format!("the stored apps.yaml does not parse: {error}"),
            );
            return None;
        }
    };
    reject_batch_collisions(batch, &apps, problems);
    if batch.is_empty() && problems.is_empty() {
        problems.insert(
            "form".to_string(),
            "Add at least one app to create a deployment".to_string(),
        );
    }
    Some((repo, apps))
}

fn reject_batch_collisions(
    batch: &[(usize, App)],
    existing: &[App],
    problems: &mut BTreeMap<String, String>,
) {
    let mut seen_names = BTreeSet::new();
    let mut seen_ports = BTreeSet::new();
    for (index, app) in batch {
        let name = app.name.as_str();
        if !seen_names.insert(name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} appears twice in this deployment"));
        }
        let port = app.port.get();
        if !seen_ports.insert(port) {
            problems
                .entry(format!("members[{index}].port"))
                .or_insert(format!("port {port} is used twice in this deployment"));
        }
        if existing.iter().any(|other| other.name.as_str() == name) {
            problems
                .entry(format!("members[{index}].name"))
                .or_insert(format!("{name} already exists; edit it instead"));
        }
        if let Some(owner) = existing.iter().find(|other| other.port.get() == port) {
            problems
                .entry(format!("members[{index}].port"))
                .or_insert(format!("port {port} already belongs to {}", owner.name));
        }
    }
}
