pub(crate) mod rules;
pub(crate) mod validator;
pub(crate) mod violation;

use rules::{
    backup, cold_start_budget, cpu_limits, health_matches_kind, health_path, idle_timeout,
    mem_floor, no_secrets_in_env, port_matches_kind, volumes,
};
pub(crate) use validator::check_document_size;
pub use validator::{validate, validate_with, SpecValidator};
pub use violation::{
    Violation, BUDGET_LIMIT_MIB, COLD_START_SECS, IDLE_TIMEOUT_SECS, MAX_APPS, MAX_CPU,
    MAX_HEALTH_PATH_BYTES, MAX_SPEC_BYTES, PER_WORKLOAD_OVERHEAD_MIB,
};

use crate::app::App;

pub fn check(app: &App) -> Result<(), Violation> {
    port_matches_kind(app)?;
    health_matches_kind(app)?;
    mem_floor(app)?;
    cpu_limits(app)?;
    idle_timeout(app)?;
    cold_start_budget(app)?;
    health_path(app)?;
    no_secrets_in_env(app)?;
    volumes(app)?;
    backup(app)?;
    Ok(())
}

/// A cycle would render `After=` in both directions; systemd then refuses the
/// transaction ("Found ordering cycle"), so the deployment would never start or
/// stop. Reject it when the spec is read, with the cycle in the message.
pub(crate) fn link_cycles(apps: &[App]) -> Result<(), Violation> {
    fn visit<'a>(
        app: &'a App,
        apps: &'a [App],
        state: &mut std::collections::BTreeMap<&'a str, u8>,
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
            if let Some(target) = apps.iter().find(|other| &other.name == link) {
                if let Some(cycle) = visit(target, apps, state, path) {
                    return Some(cycle);
                }
            }
        }
        path.pop();
        state.insert(app.name.as_str(), 2);
        None
    }

    let mut state = std::collections::BTreeMap::new();
    for app in apps {
        let mut path = Vec::new();
        if let Some(cycle) = visit(app, apps, &mut state, &mut path) {
            return Err(Violation::LinkCycle {
                path: cycle.join(" -> "),
            });
        }
    }
    Ok(())
}

pub(crate) fn deployment_links(apps: &[App]) -> Result<(), Violation> {
    for app in apps {
        let group = app.deployment_name();
        for link in &app.links {
            let Some(target) = apps.iter().find(|other| &other.name == link) else {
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
