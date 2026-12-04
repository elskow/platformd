use serde::{Deserialize, Serialize};
use std::io::Write;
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
    write_atomic(path, body.as_bytes()).map_err(|error| SnapshotError::Io {
        path: error.path,
        source: error.source,
    })
}

pub(crate) struct WriteError {
    pub path: PathBuf,
    pub source: std::io::Error,
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), WriteError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| WriteError {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp).map_err(|source| WriteError {
        path: tmp.clone(),
        source,
    })?;
    file.write_all(bytes).map_err(|source| WriteError {
        path: tmp.clone(),
        source,
    })?;
    file.sync_all().map_err(|source| WriteError {
        path: tmp.clone(),
        source,
    })?;
    drop(file);
    std::fs::rename(&tmp, path).map_err(|source| WriteError {
        path: path.to_path_buf(),
        source,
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
