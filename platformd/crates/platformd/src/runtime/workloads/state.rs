use super::lifecycle::Lifecycle;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkloadState {
    pub lifecycle: Lifecycle,
    pub port: u16,
    #[serde(default)]
    pub kind: platform_domain::Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_env_file: Option<String>,
    pub since: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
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

    pub fn snapshot(&self) -> crate::runtime::snapshot::Snapshot {
        crate::runtime::snapshot::Snapshot::new(
            self.generation,
            self.workloads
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
