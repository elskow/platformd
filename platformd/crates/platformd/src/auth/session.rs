use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SESSION_ID_BYTES: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub username: String,
    pub created_at: u64,
    pub expires_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Sessions {
    #[serde(default)]
    entries: BTreeMap<String, Session>,

    #[serde(skip)]
    revision: u64,
}

impl Sessions {
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn load(path: &Path) -> Result<Self, SessionError> {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Sessions::default()),
            Err(source) => {
                return Err(SessionError::Io {
                    path: path.into(),
                    source,
                })
            }
        };
        serde_json::from_str(&raw).map_err(|source| SessionError::Json {
            path: path.into(),
            source,
        })
    }

    pub fn store(&self, path: &Path) -> Result<(), SessionError> {
        let raw = serde_json::to_string(self).map_err(|source| SessionError::Json {
            path: path.into(),
            source,
        })?;
        crate::auth::private_file::write_private(path, &raw).map_err(|source| SessionError::Io {
            path: path.into(),
            source,
        })
    }

    pub fn create(&mut self, username: &str, now: u64, ttl_secs: u64) -> String {
        self.revision = self.revision.wrapping_add(1);
        let id = new_session_id();
        self.entries.insert(
            id.clone(),
            Session {
                username: username.to_string(),
                created_at: now,
                expires_at: now.saturating_add(ttl_secs),
            },
        );
        id
    }

    pub fn lookup(&self, id: &str, now: u64) -> Option<&Session> {
        self.entries
            .get(id)
            .filter(|session| session.expires_at > now)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let removed = self.entries.remove(id).is_some();
        if removed {
            self.revision = self.revision.wrapping_add(1);
        }
        removed
    }

    pub fn remove_user(&mut self, username: &str) {
        let before = self.entries.len();
        self.entries
            .retain(|_, session| session.username != username);
        if self.entries.len() != before {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn prune(&mut self, now: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, session| session.expires_at > now);
        let dropped = before - self.entries.len();
        if dropped > 0 {
            self.revision = self.revision.wrapping_add(1);
        }
        dropped
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn new_session_id() -> String {
    let mut bytes = [0u8; SESSION_ID_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    super::hex::encode(&bytes)
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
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
