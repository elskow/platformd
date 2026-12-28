use super::port::{Activation, ActivationError, DeploymentAction};
use super::systemd_bus;
use platform_domain::{Name, UnitStatus};
use std::time::Duration;

#[derive(Debug, Default, Clone, Copy)]
pub struct Systemd;

impl Systemd {
    pub fn new() -> Self {
        Systemd
    }
}

impl Activation for Systemd {
    fn daemon_reload(&self) -> Result<(), ActivationError> {
        systemd_bus::daemon_reload()
    }

    fn ensure_network(&self) -> Result<(), ActivationError> {
        systemd_bus::ensure_network()
    }

    fn start_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::start_unit(name)
    }

    fn restart_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::restart_unit(name)
    }

    fn start_units(&self, names: &[Name]) -> Vec<(Name, ActivationError)> {
        names
            .iter()
            .filter_map(|name| {
                self.start_unit(name)
                    .err()
                    .map(|source| (name.clone(), source))
            })
            .collect()
    }

    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::stop_unit(name)
    }

    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::reset_failed(name)
    }

    fn freeze_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::freeze_unit(name)
    }

    fn thaw_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::thaw_unit(name)
    }

    fn reclaim_unit(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::reclaim_unit(name)
    }

    fn cleanup_legacy(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::cleanup_legacy(name)
    }

    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError> {
        systemd_bus::stop_and_disable(name)
    }

    fn control_deployment(
        &self,
        unit: &str,
        action: DeploymentAction,
    ) -> Result<(), ActivationError> {
        systemd_bus::control_deployment(unit, action)
    }

    fn start_deployments(&self, deployments: &[String]) -> Vec<(String, ActivationError)> {
        systemd_bus::start_deployments(deployments)
    }

    fn inspect(&self, name: &Name) -> Result<UnitStatus, ActivationError> {
        systemd_bus::inspect(name)
    }

    fn inspect_many(&self, names: &[Name]) -> Vec<(Name, UnitStatus)> {
        systemd_bus::inspect_many(names)
    }

    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget: Duration,
    ) -> Result<Duration, ActivationError> {
        super::probe::probe_health(container_port, path, budget.as_secs())
    }
}
