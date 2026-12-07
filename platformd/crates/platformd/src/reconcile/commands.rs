use super::{Reconcile, TickError, NODE};
use crate::runtime::activation::Activation;
use crate::runtime::install::InstallDirs;
use std::path::PathBuf;

impl Reconcile {
    pub fn retry(&self, name: &platform_domain::Name) -> Result<bool, TickError> {
        if self.config.manage_systemd {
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
        let dirs = InstallDirs::under_home(&self.dirs.home);
        if !crate::runtime::install::has_lastgood(&dirs, name) {
            return Err(format!("no last-good units recorded for {name}"));
        }
        let restored =
            crate::runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
        if restored.is_empty() {
            return Err(format!("last-good directory for {name} is empty"));
        }
        if self.config.manage_systemd {
            let _ = NODE.daemon_reload();
        }
        Ok(restored)
    }

    pub fn refresh_status(&self) -> Result<Vec<crate::runtime::workloads::Transition>, TickError> {
        if !self.config.manage_systemd {
            return Ok(Vec::new());
        }
        let (observed, snapshot) = self.store.update(&self.state_path(), |state| {
            let observed =
                crate::runtime::workloads::observe_recorded(&NODE, &mut *state, crate::unix_now());
            Ok::<_, TickError>((observed, state.snapshot()))
        })?;
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        crate::runtime::snapshot::write(&self.dirs.snapshot, &snapshot)?;
        Ok(observed)
    }
}
