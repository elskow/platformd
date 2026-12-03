use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub at: u64,
    pub actor: String,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AuditLog {
    #[serde(default)]
    entries: Vec<Entry>,
    /// Bumped by every mutation, so a caller can persist only what changed.
    /// Not part of the on-disk format: it is bookkeeping, and `WRITTEN` starts
    /// empty, so the first persist after a load writes every component.
    #[serde(skip)]
    revision: u64,
}

impl AuditLog {
    /// Monotonic counter used to skip an unchanged store.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn load(path: &Path) -> Result<Self, AuditError> {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AuditLog::default()),
            Err(source) => {
                return Err(AuditError::Io {
                    path: path.into(),
                    source,
                })
            }
        };
        serde_json::from_str(&raw).map_err(|source| AuditError::Json {
            path: path.into(),
            source,
        })
    }

    pub fn store(&self, path: &Path) -> Result<(), AuditError> {
        let raw = serde_json::to_string_pretty(self).map_err(|source| AuditError::Json {
            path: path.into(),
            source,
        })?;
        crate::auth::private_file::write_private(path, &raw).map_err(|source| AuditError::Io {
            path: path.into(),
            source,
        })
    }

    pub fn record(
        &mut self,
        actor: &str,
        action: &str,
        subject: Option<&str>,
        detail: Option<&str>,
        now: u64,
    ) {
        self.revision = self.revision.wrapping_add(1);
        self.entries.insert(
            0,
            Entry {
                at: now,
                actor: actor.to_string(),
                action: action.to_string(),
                subject: subject.map(str::to_string),
                detail: detail.map(str::to_string),
            },
        );
        self.entries.truncate(MAX_ENTRIES);
    }

    pub fn recent(&self, limit: usize) -> &[Entry] {
        let end = limit.min(self.entries.len());
        &self.entries[..end]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {source}", path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}
