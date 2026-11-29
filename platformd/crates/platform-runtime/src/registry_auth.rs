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

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("platform-auth-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn basic_auth_encodes_user_and_password() {
        assert_eq!(basic_auth("user", "pass"), "dXNlcjpwYXNz");
    }

    #[test]
    fn missing_file_loads_empty() {
        let file = load(&dir("missing").join("auth.json")).expect("load");
        assert!(file.auths.is_empty());
    }

    #[test]
    fn store_round_trip_is_podman_shaped_and_owner_only() {
        let path = dir("roundtrip").join("auth.json");
        let mut file = File::default();
        file.insert("ghcr.io", basic_auth("octo", "token"));
        store(&path, &file).expect("store");
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"ghcr.io\""), "{raw}");
        assert!(raw.contains("\"auth\""), "{raw}");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, AUTH_MODE, "credentials must not be world-readable");
        let back = load(&path).expect("load");
        assert_eq!(
            back.basic("ghcr.io"),
            Some(basic_auth("octo", "token").as_str())
        );
        assert_eq!(back.basic("docker.io"), None);
    }

    #[test]
    fn ensure_secure_rejects_group_readable_files() {
        let path = dir("mode").join("auth.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{}").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        let Err(AuthError::BadMode { mode, .. }) = ensure_secure(&path) else {
            panic!("expected BadMode");
        };
        assert_eq!(mode, 0o640);
    }

    #[test]
    fn ensure_secure_passes_when_missing() {
        ensure_secure(&dir("absent").join("auth.json")).expect("missing is fine");
    }

    #[test]
    fn remove_drops_only_the_named_host() {
        let mut file = File::default();
        file.insert("a.io", "x".into());
        file.insert("b.io", "y".into());
        assert!(file.remove("a.io"));
        assert!(!file.remove("a.io"));
        assert_eq!(file.hosts(), vec!["b.io"]);
    }
}
