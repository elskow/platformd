use platform_core::{DesiredState, Host, Route};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteTable {
    routes: Vec<Route>,
}

impl RouteTable {
    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn as_slice(&self) -> &[Route] {
        &self.routes
    }

    #[doc(hidden)]
    pub fn for_test(routes: Vec<Route>) -> Self {
        RouteTable { routes }
    }

    pub fn build(desired: &DesiredState, suffix: &str) -> Result<Self, RouteError> {
        let mut routes = Vec::new();
        let mut seen: std::collections::BTreeSet<Host> = std::collections::BTreeSet::new();

        for app in desired.routed().filter(|app| app.exposes_route()) {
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

        Ok(RouteTable { routes })
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn desired(names: &[(&str, u16)]) -> DesiredState {
        let yaml = format!(
            "apps:\n{}",
            names
                .iter()
                .map(|(name, port)| format!(
                    "  - name: {name}\n    profile: go\n    image: ghcr.io/x/a@sha256:{}\n    port: {port}\n",
                    "a".repeat(64)
                ))
                .collect::<String>()
        );
        let apps = platform_core::parse(&yaml).expect("valid spec");
        let validated = platform_core::validate(apps).expect("validated");
        DesiredState {
            apps: validated
                .into_iter()
                .map(|app| platform_core::CheckedApp {
                    app,
                    readiness: platform_core::Readiness::Ready,
                })
                .collect(),
        }
    }

    #[test]
    fn builds_hosts_from_the_suffix() {
        let table = RouteTable::build(&desired(&[("go-hello", 8101)]), "example.com").unwrap();
        assert_eq!(table.as_slice()[0].host.as_str(), "go-hello.example.com");
    }

    #[test]
    fn works_without_a_suffix() {
        let table = RouteTable::build(&desired(&[("go-hello", 8101)]), "").unwrap();
        assert_eq!(table.as_slice()[0].host.as_str(), "go-hello");
    }

    #[test]
    fn rejects_duplicate_hosts() {
        let mut state = desired(&[("go-hello", 8101)]);
        let mut second = state.apps[0].app.clone();
        second.port = platform_core::DeclaredPort::new(8102).unwrap();
        second.name = platform_core::Name::new("go-hello").unwrap();
        state.apps.push(platform_core::CheckedApp {
            app: second,
            readiness: platform_core::Readiness::Ready,
        });

        let table = RouteTable::build(&state, "example.com");
        assert!(
            table.is_err(),
            "duplicate names must not produce two vhosts"
        );
    }

    #[test]
    fn unconfigured_workloads_get_no_route() {
        let mut state = desired(&[("go-hello", 8101)]);
        state.apps[0].readiness = platform_core::Readiness::MissingEnvFile {
            path: "/missing.env".into(),
            reason: "missing".into(),
        };
        let table = RouteTable::build(&state, "example.com").unwrap();
        assert!(table.is_empty());
    }
}
