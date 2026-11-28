//! The persisted shape of the world: what each workload is recorded as, plus
//! the deployment records the operator changes. Mutable policy (transitions,
//! observation) lives in [`lifecycle`]; this file only remembers.

use super::lifecycle::Lifecycle;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkloadState {
    pub lifecycle: Lifecycle,
    pub port: u16,
    #[serde(default)]
    pub kind: platform_core::Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_env_file: Option<String>,
    pub since: u64,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub generation: u64,
    pub workloads: BTreeMap<String, WorkloadState>,
    #[serde(default)]
    pub backups: BTreeMap<String, u64>,
    #[serde(default)]
    pub stopped_deployments: std::collections::BTreeSet<String>,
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
        self.write_atomic(path)
    }

    fn write_atomic(&self, path: &Path) -> Result<(), StateError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| StateError::Io {
                path: parent.into(),
                source,
            })?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|source| StateError::Json {
            path: path.into(),
            source,
        })?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, raw).map_err(|source| StateError::Io {
            path: tmp.clone(),
            source,
        })?;
        std::fs::rename(&tmp, path).map_err(|source| StateError::Io {
            path: path.into(),
            source,
        })
    }

    pub fn lifecycles(&self) -> impl Iterator<Item = Lifecycle> + '_ {
        self.workloads.values().map(|w| w.lifecycle)
    }

    pub fn snapshot(&self) -> crate::snapshot::Snapshot {
        crate::snapshot::Snapshot::new(
            self.generation,
            self.workloads
                .iter()
                .map(|(name, workload)| crate::snapshot::SnapshotApp {
                    name: name.clone(),
                    lifecycle: workload.lifecycle.as_str().to_string(),
                    port: workload.port,
                    since: workload.since,
                })
                .collect(),
        )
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
