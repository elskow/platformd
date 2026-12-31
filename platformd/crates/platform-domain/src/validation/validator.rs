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
    /// When false, skip fleet/app cap checks and allow uncapped containers.
    #[serde(default = "default_enforce_limits")]
    pub enforce_limits: bool,
}

fn default_enforce_limits() -> bool {
    true
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_apps: nonzero(MAX_APPS),
            budget_mib: BUDGET_LIMIT_MIB,
            enforce_limits: true,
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
struct SpecValidator {
    names: BTreeSet<String>,
    committed_mib: u32,
    limit_mib: Option<u32>,
}

impl SpecValidator {
    #[cfg(test)]
    fn new() -> Self {
        SpecValidator::with_limit(Some(BUDGET_LIMIT_MIB))
    }

    fn with_limit(limit_mib: Option<u32>) -> Self {
        SpecValidator {
            names: BTreeSet::new(),
            committed_mib: 0,
            limit_mib,
        }
    }

    #[cfg(test)]
    fn limit_mib(&self) -> u32 {
        self.limit_mib.unwrap_or(0)
    }

    fn add(&mut self, app: &App) -> Result<(), Violation> {
        if !self.names.insert(app.name.to_string()) {
            return Err(Violation::DuplicateName(app.name.to_string()));
        }
        check(app)?;
        let app_cost = app.mem.mib_value().saturating_add(app.kind.overhead_mib());
        if let Some(limit) = self.limit_mib {
            if app_cost > limit {
                return Err(Violation::BudgetExceeded {
                    used: app_cost,
                    limit,
                });
            }
        }
        self.committed_mib = self.committed_mib.saturating_add(app_cost);
        Ok(())
    }

    #[cfg(test)]
    fn committed_mib(&self) -> u32 {
        self.committed_mib
    }

    fn check_budget(&self) -> Result<(), Violation> {
        let Some(limit_mib) = self.limit_mib else {
            return Ok(());
        };
        let overcommit_limit = limit_mib.saturating_mul(3);
        if self.committed_mib > overcommit_limit {
            Err(Violation::BudgetExceeded {
                used: self.committed_mib,
                limit: overcommit_limit,
            })
        } else {
            Ok(())
        }
    }
}

impl Default for SpecValidator {
    fn default() -> Self {
        SpecValidator::with_limit(Some(BUDGET_LIMIT_MIB))
    }
}

pub fn validate_with(apps: Vec<App>, limits: Limits) -> Result<Vec<App>, Violation> {
    if limits.enforce_limits && apps.len() > limits.max_apps.get() {
        return Err(Violation::TooManyApps {
            limit: limits.max_apps.get(),
        });
    }
    let limit_mib = limits.enforce_limits.then_some(limits.budget_mib);
    let mut validator = SpecValidator::with_limit(limit_mib);
    for app in &apps {
        validator.add(app)?;
    }
    validator.check_budget()?;
    let index: std::collections::BTreeMap<&str, &App> =
        apps.iter().map(|app| (app.name.as_str(), app)).collect();
    links_resolve(&apps, &index)?;
    deployment_links(&apps, &index)?;
    crate::validation::link_cycles(&apps, &index)?;
    Ok(apps)
}

fn links_resolve(
    apps: &[App],
    index: &std::collections::BTreeMap<&str, &App>,
) -> Result<(), Violation> {
    for app in apps {
        for link in &app.links {
            if !index.contains_key(link.as_str()) {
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
    use crate::{App, Image, Kind, Name};

    fn app(name: &str, kind: Kind, mem_mib: u32, port: Option<u16>) -> App {
        App {
            name: Name::new(name).unwrap(),
            kind,
            deployment: None,
            image: Image::new(format!("r/a@sha256:{}", "a".repeat(64))).unwrap(),
            port,
            command: Vec::new(),
            links: Vec::new(),
            link_aliases: std::collections::BTreeMap::new(),
            health: match kind {
                Kind::Web => crate::Health::Http,
                Kind::Service => crate::Health::Tcp,
                Kind::Job => crate::Health::None,
            },
            mem: crate::Mem::mib(mem_mib),
            cpu: 0.25,
            idle_timeout: crate::Duration::secs(600),
            cold_start_budget: crate::Duration::secs(15),
            always_on: false,
            health_path: "/healthz".into(),
            env: std::collections::BTreeMap::new(),
            required_env: Vec::new(),
            env_file: None,
            volumes: Vec::new(),
            backup: None,
        }
    }

    #[test]
    fn a_sleeping_workload_costs_less_than_a_waking_one() {
        let web = app("web-app", Kind::Web, 128, None);
        let svc = app("svc-a", Kind::Service, 128, Some(5432));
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
        let mut validator = SpecValidator::with_limit(Some(200));
        validator.add(&app("a-app", Kind::Web, 128, None)).unwrap();
        validator.add(&app("b-app", Kind::Web, 128, None)).unwrap();
        assert!(
            validator.check_budget().is_ok(),
            "288 MiB declared fits inside the 3x (600 MiB) overcommit ceiling"
        );
        validator.add(&app("c-app", Kind::Web, 128, None)).unwrap();
        validator.add(&app("d-app", Kind::Web, 128, None)).unwrap();
        validator.add(&app("e-app", Kind::Web, 128, None)).unwrap();
        assert!(
            validator.check_budget().is_err(),
            "720 MiB declared exceeds the 3x (600 MiB) overcommit ceiling"
        );
        assert!(
            validator
                .add(&app("too-big", Kind::Web, 200, None))
                .is_err(),
            "a single app exceeding 200 MiB with overhead must be rejected"
        );
    }

    #[test]
    fn the_default_limit_matches_the_constant() {
        assert_eq!(SpecValidator::new().limit_mib(), BUDGET_LIMIT_MIB);
    }

    #[test]
    fn disabling_enforce_limits_bypasses_caps_but_keeps_structural_checks() {
        let limits = Limits {
            max_apps: nonzero(1),
            budget_mib: 64,
            enforce_limits: false,
        };
        let apps = vec![
            app("web-one", Kind::Web, 512, None),
            app("web-two", Kind::Web, 512, None),
        ];
        assert!(validate_with(apps, limits).is_ok());

        let dup = vec![
            app("web-one", Kind::Web, 512, None),
            app("web-one", Kind::Web, 512, None),
        ];
        assert!(matches!(
            validate_with(dup, limits),
            Err(Violation::DuplicateName(_))
        ));
    }
}
