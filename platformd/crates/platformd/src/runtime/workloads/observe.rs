use super::state::State;
use crate::runtime::activation::Activation;
use platform_domain::{DesiredState, Name, Transition};

pub fn observe_deployed(
    node: &dyn Activation,
    desired: &DesiredState,
    state: &mut State,
    now: u64,
) -> Vec<Transition> {
    let names: Vec<Name> = desired.deployed().map(|app| app.name.clone()).collect();
    observe_names(node, &names, state, now)
}

pub fn observe_recorded(node: &dyn Activation, state: &mut State, now: u64) -> Vec<Transition> {
    let names = state
        .workloads
        .keys()
        .filter_map(|name| Name::new(name.clone()).ok())
        .collect::<Vec<_>>();
    observe_names(node, &names, state, now)
}

fn observe_names(
    node: &dyn Activation,
    names: &[Name],
    state: &mut State,
    now: u64,
) -> Vec<Transition> {
    let mut out = Vec::new();
    for (name, status) in node.inspect_many(names) {
        if status.serving(
            state
                .workloads
                .get(name.as_str())
                .map_or(platform_domain::Kind::Web, |w| w.kind),
        ) {
            if let Some(workload) = state.workloads.get_mut(name.as_str()) {
                if workload.kind == platform_domain::Kind::Web {
                    if let Some(cpu_usec) = crate::runtime::metrics::bridge_cpu_usec(&name) {
                        if workload.last_bridge_cpu_usec == 0 {
                            workload.last_bridge_cpu_usec = cpu_usec;
                            if workload.last_active == 0 {
                                workload.last_active = now;
                            }
                        } else if cpu_usec > workload.last_bridge_cpu_usec {
                            workload.last_bridge_cpu_usec = cpu_usec;
                            workload.last_active = now;
                        }
                    }
                }
            }
        }
        for transition in state.observe(&name, &status, now) {
            if transition.to.is_some() {
                out.push(transition);
            }
        }
    }
    out
}
