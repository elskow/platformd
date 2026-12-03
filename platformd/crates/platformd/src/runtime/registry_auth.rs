use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const AUTH_MODE: u32 = 0o600;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path} does not parse as auth.json: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{path} has mode {mode:o}, expected 600; registry credentials must be owner-only")]
    BadMode { path: PathBuf, mode: u32 },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct File {
    #[serde(default)]
    pub auths: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    #[serde(default)]
    pub auth: String,
}

impl File {
    pub fn basic(&self, host: &str) -> Option<&str> {
        self.auths
            .get(host)
            .map(|entry| entry.auth.as_str())
            .filter(|auth| !auth.is_empty())
    }

    pub fn insert(&mut self, host: &str, auth: String) {
        self.auths.insert(host.to_string(), Entry { auth });
    }

    pub fn remove(&mut self, host: &str) -> bool {
        self.auths.remove(host).is_some()
    }

    pub fn hosts(&self) -> Vec<&str> {
        self.auths.keys().map(String::as_str).collect()
    }
}

pub fn basic_auth(username: &str, password: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"))
}

pub fn load(path: &Path) -> Result<File, AuthError> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(File::default()),
        Err(source) => {
            return Err(AuthError::Io {
                path: path.into(),
                source,
            })
        }
    };
    if raw.trim().is_empty() {
        return Ok(File::default());
    }
    serde_json::from_str(&raw).map_err(|source| AuthError::Json {
        path: path.into(),
        source,
    })
}

pub fn store(path: &Path, file: &File) -> Result<(), AuthError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| AuthError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let raw = serde_json::to_string_pretty(file).map_err(|source| AuthError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    std::fs::write(path, raw.as_bytes()).map_err(|source| AuthError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(AUTH_MODE)).map_err(
        |source| AuthError::Io {
            path: path.to_path_buf(),
            source,
        },
    )?;
    Ok(())
}

pub fn ensure_secure(path: &Path) -> Result<(), AuthError> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(AuthError::Io {
                path: path.into(),
                source,
            })
        }
    };
    let mode = meta.permissions().mode() & 0o777;
    if mode != AUTH_MODE {
        return Err(AuthError::BadMode {
            path: path.into(),
            mode,
        });
    }
    Ok(())
}
