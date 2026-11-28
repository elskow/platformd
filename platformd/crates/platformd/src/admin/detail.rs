use platform_core::{Name, Port};
use platform_runtime::workloads::{State, WorkloadState};
use serde::Serialize;
use std::collections::BTreeMap;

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
    pub recent_logs: Vec<LogLine>,
}

impl Detail {
    pub fn find(state: &State, name: &Name) -> Option<Self> {
        let workload = state.workloads.get(name.as_str())?;
        Some(Detail::describe(state.generation, name.as_str(), workload))
    }

    fn describe(generation: u64, name: &str, workload: &WorkloadState) -> Self {
        Detail {
            generation,
            name: name.to_string(),
            lifecycle: workload.lifecycle.as_str().to_string(),
            port: workload.port,
            missing_env_file: workload.missing_env_file.clone(),
            since: workload.since,
            next_step: next_step(name, workload),
            recent_logs: Vec::new(),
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
        if matches!(self.lifecycle.as_str(), "failed" | "running" | "waking") {
            self.recent_logs = Name::new(self.name.clone())
                .ok()
                .and_then(|name| recent_logs(&name, lines).ok())
                .unwrap_or_default();
        }
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("detail contains only serialisable fields")
    }
}

fn next_step(name: &str, workload: &WorkloadState) -> Option<String> {
    crate::guidance::for_workload(name, workload).remedy
}

pub fn ports_in_use(state: &State) -> BTreeMap<String, u16> {
    state
        .workloads
        .iter()
        .filter_map(|(name, workload)| {
            Port::new(workload.port)
                .ok()
                .map(|port| (name.clone(), port.get()))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LogLine {
    pub timestamp: String,
    pub message: String,
}

pub fn recent_logs(name: &Name, lines: usize) -> Result<Vec<LogLine>, String> {
    let unit = format!("app-{name}.service");
    let output = std::process::Command::new("journalctl")
        .args([
            "--user",
            "-u",
            &unit,
            "-n",
            &lines.to_string(),
            "--no-pager",
            "-o",
            "short-iso",
        ])
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let (timestamp, message) = line.split_once(' ')?;
            Some(LogLine {
                timestamp: timestamp.to_string(),
                message: message.to_string(),
            })
        })
        .collect())
}
