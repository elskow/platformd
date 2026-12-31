use crate::runtime::install::RetiredApp;
use platform_domain::Lifecycle;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkloadState {
    pub lifecycle: Lifecycle,
    pub port: u16,
    #[serde(default)]
    pub kind: platform_domain::Kind,
    #[serde(default)]
    pub always_on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_env_file: Option<String>,
    pub since: u64,
    #[serde(default)]
    pub last_active: u64,
}

impl WorkloadState {
    pub fn auto_sleeps(&self) -> bool {
        self.kind.auto_sleeps() && !self.always_on
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct State {
    pub generation: u64,
    pub workloads: BTreeMap<String, WorkloadState>,
    #[serde(default)]
    pub backups: BTreeMap<String, u64>,
    #[serde(default)]
    pub stopped_deployments: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub retired: BTreeMap<String, RetiredApp>,
}

impl State {
    pub fn load(path: &Path) -> Result<Self, StateError> {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(State::default()),
            Err(source) => {
                return Err(StateError::Io {
                    path: path.into(),
                    source,
                })
            }
        };
        serde_json::from_str(&raw).map_err(|source| StateError::Json {
            path: path.into(),
            source,
        })
    }

    pub fn store(&self, path: &Path) -> Result<(), StateError> {
        let raw = serde_json::to_string_pretty(self).map_err(|source| StateError::Json {
            path: path.into(),
            source,
        })?;
        crate::runtime::atomic::write_atomic(path, raw.as_bytes()).map_err(|source| {
            StateError::Io {
                path: path.to_path_buf(),
                source,
            }
        })
    }

    pub fn lifecycles(&self) -> impl Iterator<Item = Lifecycle> + '_ {
        self.workloads.values().map(|w| w.lifecycle)
    }

    pub fn snapshot_equal(&self, other: &State) -> bool {
        self.generation == other.generation
            && self.workloads.len() == other.workloads.len()
            && self.workloads.iter().zip(&other.workloads).all(
                |((name, left), (other_name, right))| {
                    name == other_name
                        && left.lifecycle == right.lifecycle
                        && left.port == right.port
                        && left.since == right.since
                        && left.kind == right.kind
                        && left.always_on == right.always_on
                        && left.deployment == right.deployment
                },
            )
    }

    pub fn snapshot(&self) -> crate::runtime::snapshot::Snapshot {
        crate::runtime::snapshot::Snapshot {
            generation: self.generation,
            apps: self
                .workloads
                .iter()
                .map(|(name, workload)| crate::runtime::snapshot::SnapshotApp {
                    name: name.clone(),
                    lifecycle: workload.lifecycle.as_str().to_string(),
                    port: workload.port,
                    since: workload.since,
                    kind: workload.kind.label().to_string(),
                    deployment: workload.deployment.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("{}: {source}", path.display())]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {source}", path.display())]
    Json {
        path: std::path::PathBuf,
        #[source]
        source: serde_json::Error,
    },
}
