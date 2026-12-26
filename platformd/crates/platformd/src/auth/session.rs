use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SESSION_ID_BYTES: usize = 32;
const MAX_SESSIONS_PER_USER: usize = 16;
const MAX_SESSIONS_GLOBAL: usize = 1024;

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
        let normalised = username.trim().to_ascii_lowercase();
        self.prune(now);
        // Cap per-user sessions, evicting the oldest first.
        let mut user_sessions: Vec<(u64, String)> = self
            .entries
            .iter()
            .filter(|(_, s)| s.username == normalised)
            .map(|(id, s)| (s.created_at, id.clone()))
            .collect();
        if user_sessions.len() >= MAX_SESSIONS_PER_USER {
            user_sessions.sort_by_key(|(at, _)| *at);
            let drop_count = user_sessions.len() - MAX_SESSIONS_PER_USER + 1;
            for (_, old_id) in user_sessions.into_iter().take(drop_count) {
                self.entries.remove(&old_id);
            }
        }
        // Cap global sessions, evicting the oldest first.
        if self.entries.len() >= MAX_SESSIONS_GLOBAL {
            let mut all: Vec<(u64, String)> = self
                .entries
                .iter()
                .map(|(id, s)| (s.created_at, id.clone()))
                .collect();
            all.sort_by_key(|(at, _)| *at);
            let drop_count = all.len() - MAX_SESSIONS_GLOBAL + 1;
            for (_, old_id) in all.into_iter().take(drop_count) {
                self.entries.remove(&old_id);
            }
        }
        self.revision = self.revision.wrapping_add(1);
        let id = new_session_id();
        self.entries.insert(
            id.clone(),
            Session {
                username: normalised,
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

    pub fn remove_user(&mut self, username: &str) -> Vec<String> {
        let normalised = username.trim().to_ascii_lowercase();
        let removed: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, session)| session.username == normalised)
            .map(|(id, _)| id.clone())
            .collect();
        if !removed.is_empty() {
            for id in &removed {
                self.entries.remove(id);
            }
            self.revision = self.revision.wrapping_add(1);
        }
        removed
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
