use crate::host::Host;
use crate::name::Name;
use crate::port::Port;
use crate::project::RouteSource;
use crate::spec::DesiredState;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub name: Name,
    pub host: Host,
    pub port: Port,
}

pub fn build(
    desired: &DesiredState,
    routes: &[RouteSource],
    suffix: &str,
) -> Result<Vec<Route>, RouteError> {
    let mut table = Vec::new();
    let mut seen_hosts: BTreeSet<Host> = BTreeSet::new();
    let mut seen_names: BTreeSet<Name> = BTreeSet::new();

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
        let Some(port) = checked.app.routed_port() else {
            return Err(RouteError::NotRoutable {
                name: source.name.to_string(),
            });
        };
        let host = match &source.host {
            Some(host) => host.clone(),
            None => Host::with_suffix(&source.name, suffix).map_err(|e| RouteError::BadHost {
                name: source.name.to_string(),
                reason: e.to_string(),
            })?,
        };
        if !seen_hosts.insert(host.clone()) {
            return Err(RouteError::DuplicateHost {
                host: host.to_string(),
            });
        }
        if !seen_names.insert(source.name.clone()) {
            return Err(RouteError::DuplicateApp {
                name: source.name.to_string(),
            });
        }
        table.push(Route {
            name: source.name.clone(),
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
    #[error("{name}: only a web workload with a managed port can be routed")]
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
