pub mod view;

pub use view::{Snapshot, SnapshotApp};

use crate::state::State;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn write(path: &Path, state: &State) -> Result<(), SnapshotError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SnapshotError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let body = format!("{}\n", Snapshot::from_state(state).to_json());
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
