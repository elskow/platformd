use super::{report, Reconcile, Sources, TickError, NODE};
use crate::runtime::activation::Activation;
use crate::runtime::install::InstallDirs;
use crate::runtime::projects::merge;
use crate::runtime::spec_file;
use std::path::PathBuf;
use std::sync::Arc;

pub fn spawn(api: &crate::context::Api) {
    if api.request_reconcile() {
        return;
    }
    let reconcile = Reconcile::for_api(api);
    std::thread::spawn(move || {
        let _ = reconcile.tick_now();
    });
}

impl Reconcile {
    pub fn for_api(api: &crate::context::Api) -> Self {
        Reconcile {
            config: api.shared_config(),
            dirs: api.dirs.clone(),
            dry_run: false,
            store: Arc::clone(&api.store),
            projects: Some(Arc::clone(&api.projects)),
            applied_publication: Arc::clone(&api.applied_publication),
            serial: Arc::clone(&api.reconcile_serial),
            proxy: Some(api.proxy.clone()),
        }
    }

    pub fn tick_now(&self) -> Result<report::TickSummary, TickError> {
        let report = self.tick()?;
        Ok(report::TickSummary {
            generation: report.generation,
            revision: report.revision,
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
            unmanaged: report.unmanaged,
            project_errors: report.project_errors,
            stale_projects: report.stale_projects,
            routes_applied: report.route_outcome
                == Some(crate::runtime::helper::ApplyOutcome::Applied),
            routes_error: match &report.route_outcome {
                Some(crate::runtime::helper::ApplyOutcome::Applied) | None => None,
                Some(outcome) => Some(format!("{outcome:?}")),
            },
        })
    }

    pub(super) fn sources(&self) -> Result<Sources, TickError> {
        let yaml = self.spec_file().read()?;
        let revision = spec_file::revision(&yaml);
        let spec = platform_domain::parse_fleet(&yaml)?;
        let config = self.current_config();
        let fleet = match self.projects.as_ref() {
            Some(projects) if !self.dry_run => {
                projects.poll_fleet(crate::unix_now(), &spec);
                projects.merge(spec, config.policy.fleet, config.policy.projects)?
            }
            _ => merge::local_only(spec, config.policy.fleet, config.policy.projects)?,
        };
        Ok(Sources { revision, fleet })
    }

    pub fn retry(&self, name: &platform_domain::Name) -> Result<bool, TickError> {
        if self.current_config().manage_systemd {
            let _ = NODE.reset_failed(name);
        }
        let report = self.tick()?;
        Ok(report.transitions.iter().any(|transition| {
            &transition.name == name
                && transition.from == Some(crate::runtime::workloads::Lifecycle::Failed)
                && transition.to.is_some()
        }))
    }

    pub fn restore_units(&self, name: &platform_domain::Name) -> Result<Vec<PathBuf>, String> {
        let dirs = InstallDirs::from_config(&self.dirs.home, &self.dirs.env_files);
        if !crate::runtime::install::has_lastgood(&dirs, name) {
            return Err(format!("no last-good units recorded for {name}"));
        }
        let restored =
            crate::runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
        if restored.is_empty() {
            return Err(format!("last-good directory for {name} is empty"));
        }
        if self.current_config().manage_systemd {
            let _ = NODE.daemon_reload();
        }
        Ok(restored)
    }

    pub fn refresh_status(&self) -> Result<Vec<crate::runtime::workloads::Transition>, TickError> {
        if !self.current_config().manage_systemd {
            return Ok(Vec::new());
        }
        let names = {
            let state = self.store.load_shared(self.state_path_ref())?;
            state
                .workloads
                .keys()
                .filter_map(|name| platform_domain::Name::new(name.clone()).ok())
                .collect::<Vec<_>>()
        };
        let inspected = NODE.inspect_many(&names);
        let (observed, snapshot) = self.store.update(self.state_path_ref(), |state| {
            let observed =
                crate::runtime::workloads::apply_inspected(&inspected, state, crate::unix_now());
            Ok::<_, TickError>((observed, state.snapshot()))
        })?;
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        crate::runtime::snapshot::write(&self.dirs.snapshot, &snapshot)?;
        Ok(observed)
    }
}
