use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
}

impl Snapshot {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("snapshot contains only serialisable fields")
    }
}

pub fn write(path: &Path, snapshot: &Snapshot) -> Result<(), SnapshotError> {
    let body = format!("{}\n", snapshot.to_json());
    crate::runtime::atomic::write_atomic_derived(path, body.as_bytes()).map_err(|source| {
        SnapshotError::Io {
            path: path.to_path_buf(),
            source,
        }
    })
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
