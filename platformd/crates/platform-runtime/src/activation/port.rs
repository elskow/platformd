use platform_core::{Name, UnitStatus};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ActivationError {
    #[error("spawn failed: {0}")]
    Spawn(#[source] std::io::Error),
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
    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError>;
    fn enable_socket(&self, name: &Name) -> Result<(), ActivationError>;
    fn disable_socket(&self, name: &Name) -> Result<(), ActivationError>;
    fn ensure_socket(&self, name: &Name) -> Result<(), ActivationError>;
    fn restart_bridge(&self, name: &Name) -> Result<(), ActivationError>;
    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError>;
    fn control_deployment(
        &self,
        unit: &str,
        action: DeploymentAction,
    ) -> Result<(), ActivationError>;
    fn inspect(&self, name: &Name) -> Result<UnitStatus, ActivationError>;
    fn bridge_is_active(&self, name: &Name) -> Result<bool, ActivationError>;
    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget: Duration,
    ) -> Result<Duration, ActivationError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    DaemonReload,
    EnsureNetwork,
    Start(Name),
    Stop(Name),
    ResetFailed(Name),
    EnableSocket(Name),
    DisableSocket(Name),
    EnsureSocket(Name),
    RestartBridge(Name),
    StopAndDisable(Name),
    ControlDeployment {
        unit: String,
        action: DeploymentAction,
    },
    ProbeHealth {
        port: u16,
    },
}

#[derive(Debug, Default)]
pub struct Recording {
    pub calls: std::sync::Mutex<Vec<Call>>,
    pub fail_on: Option<Call>,
}

impl Recording {
    pub fn new() -> Self {
        Recording::default()
    }

    pub fn failing(on: Call) -> Self {
        Recording {
            calls: std::sync::Mutex::new(Vec::new()),
            fail_on: Some(on),
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("call log poisoned").clone()
    }

    fn record(&self, call: Call) -> Result<(), ActivationError> {
        let failing = self.fail_on.as_ref().is_some_and(|f| f == &call);
        self.calls.lock().expect("call log poisoned").push(call);
        if failing {
            return Err(ActivationError::Failed {
                stderr: "injected failure".into(),
            });
        }
        Ok(())
    }
}

impl Activation for Recording {
    fn daemon_reload(&self) -> Result<(), ActivationError> {
        self.record(Call::DaemonReload)
    }

    fn ensure_network(&self) -> Result<(), ActivationError> {
        self.record(Call::EnsureNetwork)
    }

    fn start_unit(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::Start(name.clone()))
    }

    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::Stop(name.clone()))
    }

    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::ResetFailed(name.clone()))
    }

    fn enable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::EnableSocket(name.clone()))
    }

    fn disable_socket(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::DisableSocket(name.clone()))
    }

    fn ensure_socket(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::EnsureSocket(name.clone()))
    }

    fn restart_bridge(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::RestartBridge(name.clone()))
    }

    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::StopAndDisable(name.clone()))
    }

    fn control_deployment(
        &self,
        unit: &str,
        action: DeploymentAction,
    ) -> Result<(), ActivationError> {
        self.record(Call::ControlDeployment {
            unit: unit.to_string(),
            action,
        })
    }

    fn inspect(&self, _name: &Name) -> Result<UnitStatus, ActivationError> {
        Ok(UnitStatus::default())
    }

    fn bridge_is_active(&self, _name: &Name) -> Result<bool, ActivationError> {
        Ok(false)
    }

    fn probe_health(
        &self,
        container_port: u16,
        _path: &str,
        _budget: Duration,
    ) -> Result<Duration, ActivationError> {
        self.record(Call::ProbeHealth {
            port: container_port,
        })?;
        Ok(Duration::from_millis(1))
    }
}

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

    fn stop_unit(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn reset_failed(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn enable_socket(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn disable_socket(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn ensure_socket(&self, _name: &Name) -> Result<(), ActivationError> {
        Ok(())
    }

    fn restart_bridge(&self, _name: &Name) -> Result<(), ActivationError> {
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

    fn bridge_is_active(&self, _name: &Name) -> Result<bool, ActivationError> {
        Ok(false)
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
