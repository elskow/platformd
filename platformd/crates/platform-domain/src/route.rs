use crate::host::Host;
use crate::name::Name;
use crate::port::{Port, Ports};
use crate::project::RouteSource;
use crate::spec::DesiredState;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub name: Name,
    pub host: Host,
    pub port: Port,
}

pub fn build(
    desired: &DesiredState,
    routes: &[RouteSource],
    ports: &Ports,
    suffix: &str,
) -> Result<Vec<Route>, RouteError> {
    let mut explicit: BTreeMap<&Name, &RouteSource> = BTreeMap::new();
    for source in routes {
        let Some(checked) = desired
            .apps
            .iter()
            .find(|checked| checked.app.name == source.name)
        else {
            return Err(RouteError::UnknownApp {
                name: source.name.to_string(),
            });
        };
        if !checked.readiness.is_ready() {
            return Err(RouteError::NotDeployed {
                name: source.name.to_string(),
            });
        }
        if !checked.app.exposes_route() {
            return Err(RouteError::NotRoutable {
                name: source.name.to_string(),
            });
        }
        if explicit.insert(&source.name, source).is_some() {
            return Err(RouteError::DuplicateApp {
                name: source.name.to_string(),
            });
        }
    }

    let mut table = Vec::new();
    let mut seen_hosts: BTreeSet<Host> = BTreeSet::new();

    for checked in &desired.apps {
        if !checked.readiness.is_ready() || !checked.app.exposes_route() {
            continue;
        }
        let override_entry = explicit.get(&checked.app.name).copied();
        if override_entry.is_some_and(|entry| entry.disabled) {
            continue;
        }
        let host = if let Some(host) = override_entry.and_then(|entry| entry.host.as_ref()) {
            host.clone()
        } else {
            if suffix.trim().is_empty() {
                if override_entry.is_some() {
                    return Err(RouteError::BadHost {
                        name: checked.app.name.to_string(),
                        reason: "no dns suffix configured".to_string(),
                    });
                }
                continue;
            }
            Host::with_suffix(&checked.app.name, suffix).map_err(|e| RouteError::BadHost {
                name: checked.app.name.to_string(),
                reason: e.to_string(),
            })?
        };
        let Some(port) = ports.recorded(&checked.app.name) else {
            return Err(RouteError::NotRoutable {
                name: checked.app.name.to_string(),
            });
        };
        if !seen_hosts.insert(host.clone()) {
            return Err(RouteError::DuplicateHost {
                host: host.to_string(),
            });
        }
        table.push(Route {
            name: checked.app.name.clone(),
            host,
            port,
        });
    }

    Ok(table)
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RouteError {
    #[error("{name}: cannot build a host from the configured suffix ({reason})")]
    BadHost { name: String, reason: String },
    #[error("{name}: only a web workload with an assigned proxy port can be routed")]
    NotRoutable { name: String },
    #[error("two workloads would answer on {host}")]
    DuplicateHost { host: String },
    #[error("{name}: app already has a route")]
    DuplicateApp { name: String },
    #[error("{name}: route names no app")]
    UnknownApp { name: String },
    #[error("{name}: route names an app that is not deployed")]
    NotDeployed { name: String },
}
