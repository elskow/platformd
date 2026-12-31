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
    let inspected = node.inspect_many(names);
    apply_inspected(&inspected, state, now)
}

pub fn apply_inspected(
    inspected: &[(Name, platform_domain::UnitStatus)],
    state: &mut State,
    now: u64,
) -> Vec<Transition> {
    let mut out = Vec::new();
    for (name, status) in inspected {
        for transition in state.observe(name, status, now) {
            if transition.to.is_some() {
                out.push(transition);
            }
        }
    }
    out
}
