use platform_domain::{Name, UnitStatus};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ActivationError {
    #[error("{stderr}")]
    Failed { stderr: String },
    #[error("timed out after {0}s")]
    Timeout(u64),
}

#[derive(Debug, thiserror::Error)]
#[error("{target}: {source}")]
pub struct OperationError {
    pub target: String,
    #[source]
    pub source: ActivationError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeploymentAction {
    Start,
    Stop,
}

impl DeploymentAction {
    pub fn as_systemctl(&self) -> &'static str {
        match self {
            DeploymentAction::Start => "start",
            DeploymentAction::Stop => "stop",
        }
    }
}

pub trait Activation {
    fn daemon_reload(&self) -> Result<(), ActivationError>;
    fn ensure_network(&self) -> Result<(), ActivationError>;
    fn start_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn restart_unit(&self, name: &Name) -> Result<(), ActivationError>;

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
    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError>;
    fn freeze_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn thaw_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn reclaim_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn cleanup_legacy(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }
    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError>;
    fn control_deployment(
        &self,
        unit: &str,
        action: DeploymentAction,
    ) -> Result<(), ActivationError>;

    fn start_deployments(&self, deployments: &[String]) -> Vec<(String, ActivationError)> {
        deployments
            .iter()
            .filter_map(|deployment| {
                let unit = format!("deployment-{deployment}.target");
                self.control_deployment(&unit, DeploymentAction::Start)
                    .err()
                    .map(|source| (deployment.clone(), source))
            })
            .collect()
    }
    fn inspect(&self, name: &Name) -> Result<UnitStatus, ActivationError>;

    fn inspect_many(&self, names: &[Name]) -> Vec<(Name, UnitStatus)> {
        names
            .iter()
            .filter_map(|name| self.inspect(name).ok().map(|status| (name.clone(), status)))
            .collect()
    }

    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget: Duration,
    ) -> Result<Duration, ActivationError>;
}

#[derive(Debug)]
pub struct Noop;

impl Activation for Noop {
    fn daemon_reload(&self) -> Result<(), ActivationError> {
        Ok(())
    }

    fn ensure_network(&self) -> Result<(), ActivationError> {
        Ok(())
    }

    fn start_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn restart_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn stop_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn reset_failed(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn freeze_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn thaw_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn reclaim_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn stop_and_disable(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn control_deployment(
        &self,
        _unit: &str,
        _action: DeploymentAction,
    ) -> Result<(), ActivationError> {
        Ok(())
    }

    fn inspect(&self, _name: &Name) -> Result<UnitStatus, ActivationError> {
        Ok(UnitStatus::default())
    }

    fn probe_health(
        &self,
        _container_port: u16,
        _path: &str,
        _budget: Duration,
    ) -> Result<Duration, ActivationError> {
        Ok(Duration::ZERO)
    }
}
