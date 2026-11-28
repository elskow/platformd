//! The workload detail behind `/api/apps/:name`: the recorded facts plus the
//! operator's next step and, for workloads that can produce output, recent
//! journal lines. Whether logs attach is decided from the typed lifecycle at
//! build time, never by comparing display strings afterwards.

use platform_core::Name;
use platform_runtime::workloads::{State, WorkloadState};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Detail {
    pub generation: u64,
    pub name: String,
    pub lifecycle: String,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_env_file: Option<String>,
    pub since: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_step: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_logs: Vec<platform_runtime::logs::LogLine>,
    #[serde(skip)]
    logs_eligible: bool,
}

impl Detail {
    pub fn find(state: &State, name: &Name) -> Option<Self> {
        let workload = state.workloads.get(name.as_str())?;
        Some(Detail::describe(state.generation, name.as_str(), workload))
    }

    fn describe(generation: u64, name: &str, workload: &WorkloadState) -> Self {
        use platform_runtime::workloads::Lifecycle;
        Detail {
            generation,
            name: name.to_string(),
            lifecycle: workload.lifecycle.as_str().to_string(),
            port: workload.port,
            missing_env_file: workload.missing_env_file.clone(),
            since: workload.since,
            next_step: next_step(name, workload),
            recent_logs: Vec::new(),
            logs_eligible: matches!(
                workload.lifecycle,
                Lifecycle::Failed | Lifecycle::Running | Lifecycle::Waking
            ),
        }
    }

    pub fn all(state: &State) -> Vec<Self> {
        state
            .workloads
            .iter()
            .map(|(name, workload)| Detail::describe(state.generation, name, workload))
            .collect()
    }

    pub fn with_logs(mut self, lines: usize) -> Self {
        if self.logs_eligible {
            self.recent_logs = Name::new(self.name.clone())
                .ok()
                .and_then(|name| platform_runtime::logs::recent(&name, lines).ok())
                .unwrap_or_default();
        }
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("Detail contains only serialisable fields")
    }
}

fn next_step(name: &str, workload: &WorkloadState) -> Option<String> {
    crate::guidance::for_workload(name, workload).remedy
}
