use crate::host::Host;
use crate::name::Name;
use crate::port::Port;
use crate::spec::DesiredState;

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub name: Name,
    pub host: Host,
    pub port: Port,
}

pub fn build(desired: &DesiredState, suffix: &str) -> Result<Vec<Route>, RouteError> {
    let mut routes = Vec::new();
    let mut seen: std::collections::BTreeSet<Host> = std::collections::BTreeSet::new();

    for app in desired.deployed().filter(|app| app.exposes_route()) {
        let host = Host::with_suffix(&app.name, suffix).map_err(|e| RouteError::BadHost {
            name: app.name.to_string(),
            reason: e.to_string(),
        })?;
        if !seen.insert(host.clone()) {
            return Err(RouteError::DuplicateHost {
                host: host.to_string(),
            });
        }
        let Some(port) = app.routed_port() else {
            return Err(RouteError::NotRoutable {
                name: app.name.to_string(),
            });
        };
        routes.push(Route {
            name: app.name.clone(),
            host,
            port,
        });
    }

    Ok(routes)
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RouteError {
    #[error("{name}: cannot build a host from the configured suffix ({reason})")]
    BadHost { name: String, reason: String },
    #[error("{name}: only a web workload with a managed port can be routed")]
    NotRoutable { name: String },
    #[error("two workloads would answer on {host}")]
    DuplicateHost { host: String },
}
