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

/// The slim projection of a [`Report`] that the console and the JSON API show
/// after an on-demand tick. It carries counts and names, never the units.
#[derive(Debug, Clone, PartialEq)]
pub struct TickSummary {
    pub generation: u64,
    pub commit: Option<String>,
    pub apps_seen: usize,
    pub configured: usize,
    pub unconfigured: Vec<String>,
    pub routes: usize,
    pub transitioned: Vec<String>,
    pub routes_applied: bool,
    pub routes_error: Option<String>,
}

impl TickSummary {
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "generation": self.generation,
            "commit": self.commit,
            "apps_seen": self.apps_seen,
            "configured": self.configured,
            "unconfigured": self.unconfigured,
            "routes": self.routes,
            "transitioned": self.transitioned,
            "routes_applied": self.routes_applied,
            "routes_error": self.routes_error,
        })
        .to_string()
    }

    pub fn outcome_message(&self) -> Result<String, String> {
        if self.routes_applied {
            Ok(format!(
                "Reconciled to generation {}: {} apps, {} routes published.",
                self.generation, self.apps_seen, self.routes
            ))
        } else {
            Err(format!(
                "Reconciled to generation {} but nginx was NOT updated: {}",
                self.generation,
                self.routes_error
                    .as_deref()
                    .unwrap_or("helper did not confirm")
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(routes_applied: bool, error: Option<&str>) -> TickSummary {
        TickSummary {
            generation: 12,
            commit: Some("abc".into()),
            apps_seen: 3,
            configured: 2,
            unconfigured: vec!["py-worker".into()],
            routes: 2,
            transitioned: vec![],
            routes_applied,
            routes_error: error.map(str::to_string),
        }
    }

    #[test]
    fn a_published_tick_reports_the_counts() {
        let message = summary(true, None).outcome_message().expect("success");
        assert!(message.contains("generation 12"), "{message}");
        assert!(message.contains("2 routes published"), "{message}");
    }

    #[test]
    fn an_unpublished_tick_is_reported_as_a_failure() {
        let message = summary(false, Some("reload failed"))
            .outcome_message()
            .expect_err("must be an error");
        assert!(message.contains("NOT updated"), "{message}");
        assert!(message.contains("reload failed"), "{message}");
    }

    #[test]
    fn a_missing_error_still_names_the_problem() {
        let message = summary(false, None).outcome_message().expect_err("error");
        assert!(message.contains("helper did not confirm"), "{message}");
    }
}
