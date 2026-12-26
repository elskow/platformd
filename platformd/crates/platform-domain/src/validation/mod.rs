pub(crate) mod rules;
pub(crate) mod validator;
pub(crate) mod violation;

use rules::{
    backup, cold_start_budget, command, cpu_limits, env_vars, health_matches_kind, health_path,
    idle_timeout, mem_floor, no_secrets_in_env, port_matches_kind, target_port, volumes,
};
pub(crate) use violation::Violation;

pub(crate) use validator::check_document_size;
pub use validator::{validate_with, Limits};

use crate::app::App;
use std::collections::BTreeMap;

type AppRule = fn(&App) -> Result<(), Violation>;

const APP_RULES: [AppRule; 13] = [
    port_matches_kind,
    target_port,
    command,
    health_matches_kind,
    mem_floor,
    cpu_limits,
    idle_timeout,
    cold_start_budget,
    health_path,
    env_vars,
    no_secrets_in_env,
    volumes,
    backup,
];

pub fn check(app: &App) -> Result<(), Violation> {
    for rule in APP_RULES {
        rule(app)?;
    }
    Ok(())
}

/// Collect every per-app validation failure at once instead of stopping on the first rule.
pub fn check_all(app: &App) -> Vec<Violation> {
    APP_RULES
        .iter()
        .filter_map(|rule| rule(app).err())
        .collect()
}

pub(crate) fn link_cycles(apps: &[App], index: &BTreeMap<&str, &App>) -> Result<(), Violation> {
    fn visit<'a>(
        app: &'a App,
        index: &BTreeMap<&'a str, &'a App>,
        state: &mut BTreeMap<&'a str, u8>,
        path: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        match state.get(app.name.as_str()).copied().unwrap_or(0) {
            2 => return None,
            1 => {
                let start = path
                    .iter()
                    .position(|name| *name == app.name.as_str())
                    .unwrap_or(0);
                let mut cycle: Vec<String> =
                    path[start..].iter().map(|s| (*s).to_string()).collect();
                cycle.push(app.name.to_string());
                return Some(cycle);
            }
            _ => {}
        }
        state.insert(app.name.as_str(), 1);
        path.push(app.name.as_str());
        for link in &app.links {
            if let Some(target) = index.get(link.as_str()) {
                if let Some(cycle) = visit(target, index, state, path) {
                    return Some(cycle);
                }
            }
        }
        path.pop();
        state.insert(app.name.as_str(), 2);
        None
    }

    let mut state = BTreeMap::new();
    for app in apps {
        let mut path = Vec::new();
        if let Some(cycle) = visit(app, index, &mut state, &mut path) {
            return Err(Violation::LinkCycle {
                path: cycle.join(" -> "),
            });
        }
    }
    Ok(())
}

pub(crate) fn deployment_links(
    apps: &[App],
    index: &BTreeMap<&str, &App>,
) -> Result<(), Violation> {
    for app in apps {
        let group = app.deployment_name();
        for link in &app.links {
            let Some(target) = index.get(link.as_str()) else {
                continue;
            };
            let target_group = target.deployment_name();
            if target_group != group {
                return Err(Violation::CrossDeploymentLink {
                    name: app.name.to_string(),
                    target: link.to_string(),
                    deployment: match group {
                        Some(name) => name.to_string(),
                        None => String::new(),
                    },
                });
            }
        }
    }
    Ok(())
}
