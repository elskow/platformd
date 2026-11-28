//! The port every node interaction goes through.
//!
//! Production uses [`Systemd`]; tests use [`Recording`], which records the call
//! order instead of spawning `systemctl`. The ordering rules that caused real
//! outages (arm before start, disarm after stop) are therefore asserted in a
//! plain unit test, with no systemd, podman or home directory.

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

pub trait Activation {
    fn daemon_reload(&self) -> Result<(), ActivationError>;
    fn ensure_network(&self) -> Result<(), ActivationError>;
    fn start_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn stop_unit(&self, name: &Name) -> Result<(), ActivationError>;
    fn reset_failed(&self, name: &Name) -> Result<(), ActivationError>;
    /// Arm the socket. A no-op when it is already armed, or when the bridge is
    /// already serving.
    fn enable_socket(&self, name: &Name) -> Result<(), ActivationError>;
    /// Stop the socket and its bridge, so no request can wake the workload.
    fn disable_socket(&self, name: &Name) -> Result<(), ActivationError>;
    /// Heal primitive: arm an unarmed socket without disturbing a serving
    /// bridge.
    fn ensure_socket(&self, name: &Name) -> Result<(), ActivationError>;
    fn restart_bridge(&self, name: &Name) -> Result<(), ActivationError>;
    /// Stop the socket only. Used when a workload leaves the spec; the unit
    /// files are removed right after.
    fn stop_and_disable(&self, name: &Name) -> Result<(), ActivationError>;
    fn control_deployment(&self, unit: &str, action: &str) -> Result<(), ActivationError>;
    fn inspect(&self, name: &Name) -> Result<UnitStatus, String>;
    fn bridge_is_active(&self, name: &Name) -> Result<bool, String>;
    fn probe_health(
        &self,
        container_port: u16,
        path: &str,
        budget_secs: u64,
    ) -> Result<Duration, ActivationError>;
}

/// One recorded fact: what was asked of the node.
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
    ControlDeployment { unit: String, action: String },
    ProbeHealth { port: u16 },
}

/// Records calls instead of touching the node. A failing call can be injected
/// to prove that a partial failure does not silently continue.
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
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn record(&self, call: Call) -> Result<(), ActivationError> {
        let failing = self.fail_on.as_ref().is_some_and(|f| f == &call);
        self.calls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(call);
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

    fn control_deployment(&self, unit: &str, action: &str) -> Result<(), ActivationError> {
        self.record(Call::ControlDeployment {
            unit: unit.to_string(),
            action: action.to_string(),
        })
    }

    fn inspect(&self, _name: &Name) -> Result<UnitStatus, String> {
        Ok(UnitStatus::default())
    }

    fn bridge_is_active(&self, _name: &Name) -> Result<bool, String> {
        Ok(false)
    }

    fn probe_health(
        &self,
        container_port: u16,
        _path: &str,
        _budget_secs: u64,
    ) -> Result<Duration, ActivationError> {
        self.record(Call::ProbeHealth {
            port: container_port,
        })?;
        Ok(Duration::from_millis(1))
    }
}
