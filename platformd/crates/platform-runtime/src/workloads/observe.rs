use super::lifecycle::Transition;
use super::state::State;
use crate::activation::Activation;
use platform_core::{DesiredState, Name};

pub fn observe_deployed(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &mut State,
    now: u64,
) -> Vec<Transition> {
    let mut out = Vec::new();
    for app in desired.deployed() {
        let Ok(status) = node.inspect(&app.name) else {
            continue;
        };
        for transition in state.observe(&app.name, &status, now) {
            if transition.to.is_some() {
                out.push(transition);
            }
        }
    }
    out
}

pub fn observe_recorded(node: &dyn Activation, state: &mut State, now: u64) -> Vec<Transition> {
    let names = state
        .workloads
        .keys()
        .filter_map(|name| Name::new(name.clone()).ok())
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    for name in names {
        let Ok(status) = node.inspect(&name) else {
            continue;
        };
        for transition in state.observe(&name, &status, now) {
            if transition.to.is_some() {
                out.push(transition);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activation::Recording;
    use crate::workloads::lifecycle::Lifecycle;
    use crate::workloads::state::WorkloadState;
    use platform_core::{Kind, UnitStatus};

    fn state_with(lifecycle: Lifecycle) -> State {
        let mut state = State::default();
        state.workloads.insert(
            "go-hello".to_string(),
            WorkloadState {
                lifecycle,
                port: 8101,
                kind: Kind::Web,
                deployment: None,
                missing_env_file: None,
                since: 0,
            },
        );
        state
    }

    #[test]
    fn an_inactive_unit_leaves_an_asleep_workload_alone() {
        let node = Recording::new();
        let mut state = state_with(Lifecycle::Asleep);
        let transitions = observe_recorded(&node as &dyn Activation, &mut state, 10);
        assert!(
            transitions.is_empty(),
            "an uninspectable unit must not move the lifecycle"
        );
        assert_eq!(state.workloads["go-hello"].lifecycle, Lifecycle::Asleep);
    }

    #[test]
    fn inspection_results_flow_into_transitions() {
        struct Serving;
        impl Activation for Serving {
            fn daemon_reload(&self) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn ensure_network(&self) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn start_unit(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn stop_unit(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn reset_failed(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn enable_socket(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn disable_socket(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn ensure_socket(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn restart_bridge(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn stop_and_disable(&self, _: &Name) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn control_deployment(
                &self,
                _: &str,
                _: crate::activation::DeploymentAction,
            ) -> Result<(), crate::activation::ActivationError> {
                Ok(())
            }
            fn inspect(&self, _: &Name) -> Result<UnitStatus, crate::activation::ActivationError> {
                Ok(UnitStatus {
                    active: true,
                    activating: false,
                    bridge_active: true,
                    restart_count: 0,
                })
            }
            fn bridge_is_active(
                &self,
                _: &Name,
            ) -> Result<bool, crate::activation::ActivationError> {
                Ok(true)
            }
            fn probe_health(
                &self,
                _: u16,
                _: &str,
                _: std::time::Duration,
            ) -> Result<std::time::Duration, crate::activation::ActivationError> {
                Ok(std::time::Duration::from_millis(1))
            }
        }
        let node = Serving;
        let mut state = state_with(Lifecycle::Asleep);
        let transitions = observe_recorded(&node as &dyn Activation, &mut state, 10);
        assert_eq!(transitions.len(), 1);
        assert_eq!(transitions[0].to, Some(Lifecycle::Running));
    }
}
