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
    pub unmanaged: Vec<String>,
}

impl Report {
    pub fn from_desired(
        desired: &platform_core::DesiredState,
        commit: Option<String>,
        transitions: Vec<Transition>,
        routes: usize,
    ) -> Self {
        Report {
            kinds: desired
                .apps
                .iter()
                .map(|checked| (checked.app.name.clone(), checked.app.kind))
                .collect(),
            deployments: desired
                .apps
                .iter()
                .filter_map(|checked| {
                    checked
                        .app
                        .deployment_name()
                        .map(|group| (checked.app.name.clone(), group.to_string()))
                })
                .collect(),
            commit,
            apps_seen: desired.apps.len(),
            configured: desired.configured_count(),
            unconfigured: desired.unconfigured_names().cloned().collect(),
            transitions,
            routes,
            ..Report::default()
        }
    }

    pub fn changed_units(&self) -> Vec<Name> {
        self.installed
            .iter()
            .chain(self.reinstalled.iter())
            .cloned()
            .collect()
    }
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
        for name in &self.unmanaged {
            write!(f, "\n  unmanaged: {name} runs but is not declared")?;
        }
        Ok(())
    }
}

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
    pub unmanaged: Vec<String>,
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
            "unmanaged": self.unmanaged,
        })
        .to_string()
    }

    pub fn outcome_message(&self) -> Result<String, String> {
        if !self.routes_applied {
            return Err(format!(
                "Reconciled, but the web server was not updated: {}",
                self.routes_error
                    .as_deref()
                    .unwrap_or("helper did not confirm")
            ));
        }
        let mut message = format!(
            "Reconciled: {} components, {} routes published.",
            self.apps_seen, self.routes
        );
        if !self.unmanaged.is_empty() {
            message.push_str(&format!(
                " Unmanaged units running outside the spec: {}.",
                self.unmanaged.join(", ")
            ));
        }
        Ok(message)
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
            unmanaged: Vec::new(),
        }
    }

    #[test]
    fn a_published_tick_reports_the_counts() {
        let message = summary(true, None).outcome_message().expect("success");
        assert!(message.contains("Reconciled:"), "{message}");
        assert!(message.contains("2 routes published"), "{message}");
    }

    #[test]
    fn an_unpublished_tick_is_reported_as_a_failure() {
        let message = summary(false, Some("reload failed"))
            .outcome_message()
            .expect_err("must be an error");
        assert!(message.contains("was not updated"), "{message}");
        assert!(message.contains("reload failed"), "{message}");
    }

    #[test]
    fn unmanaged_units_are_named_in_the_message() {
        let mut live = summary(true, None);
        live.unmanaged = vec!["ghost".into()];
        let message = live.outcome_message().expect("success");
        assert!(
            message.contains("Unmanaged units running outside the spec: ghost."),
            "{message}"
        );
        assert!(summary(true, None)
            .outcome_message()
            .expect("x")
            .find("Unmanaged")
            .is_none());
    }

    #[test]
    fn a_missing_error_still_names_the_problem() {
        let message = summary(false, None).outcome_message().expect_err("error");
        assert!(message.contains("helper did not confirm"), "{message}");
    }
}

#[cfg(test)]
mod from_desired_tests {
    use super::*;

    fn desired() -> platform_core::DesiredState {
        let apps = platform_core::parse(
            "apps:\n- name: shop-web\n  profile: go\n  image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  deployment: shop\n- name: loose\n  profile: go\n  image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 8102\n",
        )
        .expect("spec");
        platform_core::DesiredState {
            apps: apps
                .into_iter()
                .map(|app| platform_core::CheckedApp {
                    app,
                    readiness: platform_core::Readiness::Ready,
                })
                .collect(),
        }
    }

    #[test]
    fn report_indexes_kinds_and_deployments() {
        let desired = desired();
        let report = Report::from_desired(&desired, Some("abc123".into()), Vec::new(), 2);
        assert_eq!(report.apps_seen, 2);
        assert_eq!(report.configured, 2);
        assert_eq!(report.routes, 2);
        assert_eq!(report.commit.as_deref(), Some("abc123"));
        assert_eq!(report.kinds.len(), 2);
        assert_eq!(report.deployments.len(), 1, "only shop-web is grouped");
        let web = platform_core::Name::new("shop-web").unwrap();
        assert_eq!(report.deployments[&web], "shop");
    }

    #[test]
    fn changed_units_covers_installed_and_reinstalled() {
        let desired = desired();
        let mut report = Report::from_desired(&desired, None, Vec::new(), 0);
        let web = platform_core::Name::new("shop-web").unwrap();
        let loose = platform_core::Name::new("loose").unwrap();
        report.installed.push(web.clone());
        report.reinstalled.push(loose.clone());
        assert_eq!(report.changed_units(), vec![web, loose]);
    }
}
