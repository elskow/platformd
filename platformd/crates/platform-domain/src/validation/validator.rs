use crate::app::App;
use crate::validation::check;
use crate::validation::deployment_links;
use crate::validation::violation::{Violation, BUDGET_LIMIT_MIB, MAX_APPS, MAX_SPEC_BYTES};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::num::NonZeroUsize;

/// The fleet limits a deployment may not exceed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Components allowed in one spec.
    pub max_apps: NonZeroUsize,
    /// Declared memory the spec may commit.
    pub budget_mib: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_apps: nonzero(MAX_APPS),
            budget_mib: BUDGET_LIMIT_MIB,
        }
    }
}

const fn nonzero(raw: usize) -> NonZeroUsize {
    match NonZeroUsize::new(raw) {
        Some(value) => value,
        None => panic!("a zero app limit is not a policy"),
    }
}

#[derive(Debug)]
pub struct SpecValidator {
    names: BTreeSet<String>,
    ports: BTreeSet<u16>,
    committed_mib: u32,
    limit_mib: u32,
}

impl SpecValidator {
    pub fn new() -> Self {
        SpecValidator::with_limit(BUDGET_LIMIT_MIB)
    }

    pub fn with_limit(limit_mib: u32) -> Self {
        SpecValidator {
            names: BTreeSet::new(),
            ports: BTreeSet::new(),
            committed_mib: 0,
            limit_mib,
        }
    }

    pub fn limit_mib(&self) -> u32 {
        self.limit_mib
    }

    pub fn add(&mut self, app: &App) -> Result<(), Violation> {
        if !self.names.insert(app.name.to_string()) {
            return Err(Violation::DuplicateName(app.name.to_string()));
        }
        if !self.ports.insert(app.port.get()) {
            return Err(Violation::DuplicatePort(app.port.get()));
        }
        check(app)?;
        self.committed_mib = self
            .committed_mib
            .saturating_add(app.mem.mib_value() + app.kind.overhead_mib());
        Ok(())
    }

    pub fn committed_mib(&self) -> u32 {
        self.committed_mib
    }

    pub fn check_budget(&self) -> Result<(), Violation> {
        if self.committed_mib > self.limit_mib {
            Err(Violation::BudgetExceeded {
                used: self.committed_mib,
                limit: self.limit_mib,
            })
        } else {
            Ok(())
        }
    }
}

impl Default for SpecValidator {
    fn default() -> Self {
        SpecValidator::new()
    }
}

pub fn validate(apps: Vec<App>) -> Result<Vec<App>, Violation> {
    validate_with(apps, Limits::default())
}

pub fn validate_with(apps: Vec<App>, limits: Limits) -> Result<Vec<App>, Violation> {
    if apps.len() > limits.max_apps.get() {
        return Err(Violation::TooManyApps {
            limit: limits.max_apps.get(),
        });
    }
    let mut validator = SpecValidator::with_limit(limits.budget_mib);
    for app in &apps {
        validator.add(app)?;
    }
    validator.check_budget()?;
    links_resolve(&apps)?;
    deployment_links(&apps)?;
    crate::validation::link_cycles(&apps)?;
    Ok(apps)
}

fn links_resolve(apps: &[App]) -> Result<(), Violation> {
    let names = apps
        .iter()
        .map(|app| app.name.to_string())
        .collect::<BTreeSet<_>>();
    for app in apps {
        for link in &app.links {
            if !names.contains(link.as_str()) {
                return Err(Violation::UnresolvedLink {
                    name: app.name.to_string(),
                    target: link.to_string(),
                });
            }
            if link == &app.name {
                return Err(Violation::SelfLink {
                    name: app.name.to_string(),
                });
            }
        }
    }
    Ok(())
}

pub(crate) fn check_document_size(raw: &str) -> Result<(), Violation> {
    if raw.len() > MAX_SPEC_BYTES {
        Err(Violation::SpecTooLarge)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Image, Kind, Name, Profile};

    fn app(name: &str, kind: Kind, mem_mib: u32, port: u16) -> App {
        App {
            name: Name::new(name).unwrap(),
            kind,
            deployment: None,
            profile: Profile::Generic,
            image: Image::new(format!("r/a@sha256:{}", "a".repeat(64))).unwrap(),
            port: crate::DeclaredPort::new(port).unwrap(),
            links: Vec::new(),
            health: match kind {
                Kind::Web => crate::Health::Http,
                Kind::Service => crate::Health::Tcp,
                Kind::Job => crate::Health::None,
            },
            mem: crate::Mem::mib(mem_mib),
            cpu: 0.25,
            idle_timeout: crate::Duration::secs(600),
            cold_start_budget: crate::Duration::secs(15),
            health_path: "/healthz".into(),
            env: std::collections::BTreeMap::new(),
            env_file: None,
            volumes: Vec::new(),
            backup: None,
        }
    }

    #[test]
    fn a_sleeping_workload_costs_less_than_a_waking_one() {
        let web = app("web-app", Kind::Web, 128, 8101);
        let svc = app("svc-a", Kind::Service, 128, 9001);
        let mut validator = SpecValidator::new();
        validator.add(&web).unwrap();
        validator.add(&svc).unwrap();
        let used = validator.committed_mib();
        assert_eq!(
            used,
            128 + Kind::Web.overhead_mib() + 128 + Kind::Service.overhead_mib()
        );
        assert!(
            Kind::Web.overhead_mib() > Kind::Service.overhead_mib(),
            "a web workload pays for its bridge; a service does not"
        );
    }

    #[test]
    fn the_limit_is_configurable() {
        let mut validator = SpecValidator::with_limit(200);
        validator.add(&app("a-app", Kind::Web, 128, 8101)).unwrap();
        validator.add(&app("b-app", Kind::Web, 128, 8102)).unwrap();
        assert_eq!(
            validator.committed_mib(),
            2 * (128 + Kind::Web.overhead_mib())
        );
        assert!(
            validator.check_budget().is_err(),
            "288 MiB committed against a 200 MiB limit must be rejected"
        );
    }

    #[test]
    fn the_default_limit_matches_the_constant() {
        assert_eq!(SpecValidator::new().limit_mib(), BUDGET_LIMIT_MIB);
    }
}
