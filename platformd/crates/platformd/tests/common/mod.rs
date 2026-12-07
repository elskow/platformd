use platform_domain::{Name, UnitStatus};
use platformd::runtime::activation::{Activation, ActivationError, DeploymentAction};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    DaemonReload,
    EnsureNetwork,
    Start(Name),
    Restart(Name),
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
pub(crate) struct Recording {
    pub calls: std::sync::Mutex<Vec<Call>>,
    pub fail_on: Option<Call>,
}

impl Recording {
    pub(crate) fn new() -> Self {
        Recording::default()
    }

    pub(crate) fn failing(on: Call) -> Self {
        Recording {
            calls: std::sync::Mutex::new(Vec::new()),
            fail_on: Some(on),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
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

    fn restart_unit(&self, name: &Name) -> Result<(), ActivationError> {
        self.record(Call::Restart(name.clone()))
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
