use crate::runtime::config::Paths;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub home: PathBuf,
    pub ports_tbl: PathBuf,
    pub env_files: PathBuf,
    pub state: PathBuf,
    pub snapshot: PathBuf,
    pub helper_socket: PathBuf,
    pub accounts: PathBuf,
    pub sessions: PathBuf,
    pub audit: PathBuf,
    pub backups: PathBuf,
    pub history: PathBuf,
    pub registry_auth: PathBuf,
    pub github: PathBuf,
}

impl Dirs {
    pub fn new(home: &Path, paths: &Paths) -> Self {
        Dirs {
            ports_tbl: home.join(&paths.ports_tbl),
            env_files: home.join(&paths.env_files),
            state: home.join(&paths.state),
            snapshot: home.join(&paths.snapshot),
            helper_socket: home.join(&paths.helper_socket),
            accounts: home.join(&paths.accounts),
            sessions: home.join(&paths.sessions),
            audit: home.join(&paths.audit),
            backups: home.join(&paths.backups),
            history: home.join(&paths.history),
            registry_auth: home.join(&paths.registry_auth),
            github: home.join(&paths.github),
            home: home.to_path_buf(),
        }
    }
}
