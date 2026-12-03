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
    pub fn new(generation: u64, apps: Vec<SnapshotApp>) -> Self {
        Snapshot { generation, apps }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("snapshot contains only serialisable fields")
    }
}

pub fn write(path: &Path, snapshot: &Snapshot) -> Result<(), SnapshotError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SnapshotError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let body = format!("{}\n", snapshot.to_json());
    let tmp = path.with_extension("tmp");
    write_then_rename(&tmp, path, body.as_bytes())
}

fn write_then_rename(tmp: &Path, path: &Path, body: &[u8]) -> Result<(), SnapshotError> {
    let mut file = std::fs::File::create(tmp).map_err(|source| SnapshotError::Io {
        path: tmp.to_path_buf(),
        source,
    })?;
    file.write_all(body).map_err(|source| SnapshotError::Io {
        path: tmp.to_path_buf(),
        source,
    })?;
    file.sync_all().map_err(|source| SnapshotError::Io {
        path: tmp.to_path_buf(),
        source,
    })?;
    drop(file);
    std::fs::rename(tmp, path).map_err(|source| SnapshotError::Io {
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
