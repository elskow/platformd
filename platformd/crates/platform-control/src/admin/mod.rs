pub mod detail;

pub use detail::Detail;

use crate::reconcile::{Reconcile, TickError};
use platform_runtime::config::Config;
use std::path::Path;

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
}

pub fn reconcile_now(config: &Config, home: &Path) -> Result<TickSummary, TickError> {
    let report = Reconcile::new(config.clone(), home.to_path_buf(), false).tick()?;
    Ok(TickSummary {
        generation: report.generation,
        commit: report.commit,
        apps_seen: report.apps_seen,
        configured: report.configured,
        unconfigured: report
            .unconfigured
            .iter()
            .map(ToString::to_string)
            .collect(),
        routes: report.routes,
        transitioned: report
            .transitions
            .iter()
            .map(|transition| transition.name.to_string())
            .collect(),
        routes_applied: report.route_outcome
            == Some(platform_runtime::helper::ApplyOutcome::Applied),
        routes_error: match &report.route_outcome {
            Some(platform_runtime::helper::ApplyOutcome::Applied) | None => None,
            Some(outcome) => Some(format!("{outcome:?}")),
        },
    })
}

impl TickSummary {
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
