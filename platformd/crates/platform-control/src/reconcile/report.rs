use platform_core::Name;
use platform_runtime::helper::ApplyOutcome;
use platform_runtime::workloads::Transition;
use std::fmt;

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub kinds: std::collections::BTreeMap<Name, platform_core::Kind>,
    pub deployments: std::collections::BTreeMap<Name, String>,
    pub generation: u64,
    pub commit: Option<String>,
    pub apps_seen: usize,
    pub configured: usize,
    pub unconfigured: Vec<Name>,
    pub transitions: Vec<Transition>,
    pub installed: Vec<Name>,
    pub reinstalled: Vec<Name>,
    pub uninstalled: Vec<std::path::PathBuf>,
    pub routes: usize,
    pub route_outcome: Option<ApplyOutcome>,
    pub activation_errors: Vec<String>,
    pub warm_ups: Vec<String>,
    pub backups: Vec<String>,
    pub orphans_swept: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "gen {} ({}): {} apps, {} configured, {} routes",
            self.generation,
            self.commit.as_deref().unwrap_or("local"),
            self.apps_seen,
            self.configured,
            self.routes
        )?;
        if !self.unconfigured.is_empty() {
            write!(f, ", unconfigured {:?}", self.unconfigured)?;
        }
        if let Some(outcome) = &self.route_outcome {
            write!(f, ", routes {outcome:?}")?;
        }
        for transition in &self.transitions {
            write!(
                f,
                "\n  {} {} -> {} ({})",
                transition.name,
                transition.from.map(|l| l.as_str()).unwrap_or("absent"),
                transition.to.map(|l| l.as_str()).unwrap_or("retired"),
                transition.reason
            )?;
        }
        for error in &self.activation_errors {
            write!(f, "\n  activation: {error}")?;
        }
        for warm_up in &self.warm_ups {
            write!(f, "\n  warm-up: {warm_up}")?;
        }
        for backup in &self.backups {
            write!(f, "\n  backup: {backup}")?;
        }
        for orphan in &self.orphans_swept {
            write!(f, "\n  swept: {orphan}")?;
        }
        Ok(())
    }
}
