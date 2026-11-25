use crate::state::State;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub generation: u64,
    pub apps: Vec<SnapshotApp>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SnapshotApp {
    pub name: String,
    pub lifecycle: String,
    pub port: u16,
    pub since: u64,
}

impl Snapshot {
    pub fn from_state(state: &State) -> Self {
        Snapshot {
            generation: state.generation,
            apps: state
                .workloads
                .iter()
                .map(|(name, workload)| SnapshotApp {
                    name: name.clone(),
                    lifecycle: workload.lifecycle.as_str().to_string(),
                    port: workload.port,
                    since: workload.since,
                })
                .collect(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("snapshot contains only serialisable fields")
    }
}
