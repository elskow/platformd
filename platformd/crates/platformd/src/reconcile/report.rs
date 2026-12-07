use crate::runtime::helper::ApplyOutcome;
use crate::runtime::workloads::Transition;
use platform_domain::Name;
use std::fmt;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub kinds: std::collections::BTreeMap<Name, platform_domain::Kind>,
    pub deployments: std::collections::BTreeMap<Name, String>,
    pub generation: u64,
    pub revision: Option<String>,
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
    pub project_errors: Vec<String>,
    pub stale_projects: Vec<String>,
    pub purged: Vec<String>,
    pub retention_errors: Vec<String>,
}

impl Report {
    pub fn from_desired(
        desired: &platform_domain::DesiredState,
        revision: Option<String>,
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
            revision,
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
            self.revision.as_deref().unwrap_or("local"),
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
                transition
                    .from
                    .map_or("absent", crate::runtime::workloads::Lifecycle::as_str),
                transition
                    .to
                    .map_or("retired", crate::runtime::workloads::Lifecycle::as_str),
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
        for message in &self.project_errors {
            write!(f, "\n  project {message}")?;
        }
        for name in &self.stale_projects {
            write!(f, "\n  stale {name} (left running)")?;
        }
        for purge in &self.purged {
            write!(f, "\n  purged {purge}")?;
        }
        for error in &self.retention_errors {
            write!(f, "\n  retention: {error}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TickSummary {
    pub generation: u64,
    pub revision: Option<String>,
    pub apps_seen: usize,
    pub configured: usize,
    pub unconfigured: Vec<String>,
    pub routes: usize,
    pub transitioned: Vec<String>,
    pub routes_applied: bool,
    pub routes_error: Option<String>,
    pub unmanaged: Vec<String>,
    pub project_errors: Vec<String>,
    pub stale_projects: Vec<String>,
}

impl TickSummary {
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "generation": self.generation,
            "revision": self.revision,
            "apps_seen": self.apps_seen,
            "configured": self.configured,
            "unconfigured": self.unconfigured,
            "routes": self.routes,
            "transitioned": self.transitioned,
            "routes_applied": self.routes_applied,
            "routes_error": self.routes_error,
            "unmanaged": self.unmanaged,
            "project_errors": self.project_errors,
            "stale_projects": self.stale_projects,
        })
        .to_string()
    }
}

#[cfg(test)]
mod from_desired_tests {
    use super::*;

    fn desired() -> platform_domain::DesiredState {
        let apps = platform_domain::parse(
            "apps:\n- name: shop-web\n  profile: go\n  image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  deployment: shop\n- name: loose\n  profile: go\n  image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 8102\n",
        )
        .expect("spec");
        platform_domain::DesiredState {
            apps: apps
                .into_iter()
                .map(|app| platform_domain::CheckedApp {
                    app,
                    readiness: platform_domain::Readiness::Ready,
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
        assert_eq!(report.revision.as_deref(), Some("abc123"));
        assert_eq!(report.kinds.len(), 2);
        assert_eq!(report.deployments.len(), 1, "only shop-web is grouped");
        let web = platform_domain::Name::new("shop-web").unwrap();
        assert_eq!(report.deployments[&web], "shop");
    }

    #[test]
    fn changed_units_covers_installed_and_reinstalled() {
        let desired = desired();
        let mut report = Report::from_desired(&desired, None, Vec::new(), 0);
        let web = platform_domain::Name::new("shop-web").unwrap();
        let loose = platform_domain::Name::new("loose").unwrap();
        report.installed.push(web.clone());
        report.reinstalled.push(loose.clone());
        assert_eq!(report.changed_units(), vec![web, loose]);
    }
}
