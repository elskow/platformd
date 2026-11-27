use crate::app::App;
use crate::validation::check;
use crate::validation::violation::{
    Violation, BUDGET_LIMIT_MIB, MAX_APPS, MAX_SPEC_BYTES, PER_WORKLOAD_OVERHEAD_MIB,
};
use std::collections::BTreeSet;

pub struct SpecValidator {
    names: BTreeSet<String>,
    ports: BTreeSet<u16>,
    committed_mib: u32,
}

impl SpecValidator {
    pub fn new() -> Self {
        SpecValidator {
            names: BTreeSet::new(),
            ports: BTreeSet::new(),
            committed_mib: 0,
        }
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
            .saturating_add(app.mem.mib_value() + PER_WORKLOAD_OVERHEAD_MIB);
        Ok(())
    }

    pub fn committed_mib(&self) -> u32 {
        self.committed_mib
    }

    pub fn check_budget(&self) -> Result<(), Violation> {
        if self.committed_mib > BUDGET_LIMIT_MIB {
            Err(Violation::BudgetExceeded {
                used: self.committed_mib,
                limit: BUDGET_LIMIT_MIB,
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
    if apps.len() > MAX_APPS {
        return Err(Violation::TooManyApps);
    }
    let mut validator = SpecValidator::new();
    for app in &apps {
        validator.add(app)?;
    }
    validator.check_budget()?;
    links_resolve(&apps)?;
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

pub fn check_document_size(raw: &str) -> Result<(), Violation> {
    if raw.len() > MAX_SPEC_BYTES {
        Err(Violation::SpecTooLarge)
    } else {
        Ok(())
    }
}
