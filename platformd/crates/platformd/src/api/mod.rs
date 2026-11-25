use crate::auth::AuthState;
use crate::config::Config;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub mod apps;
pub mod apps_view;
pub mod auth_pages;
pub mod backups_view;
pub mod dashboard;
pub mod pages;

pub const SESSION_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

pub struct Api {
    pub config: Config,
    pub home: PathBuf,
    pub shutdown: Arc<AtomicBool>,
    pub auth: Mutex<AuthState>,
    pub secure_cookies: bool,
}

impl Api {
    pub fn new(
        config: Config,
        home: impl Into<PathBuf>,
        shutdown: Arc<AtomicBool>,
        auth: AuthState,
    ) -> Self {
        let secure_cookies = config.api.secure_cookies;
        Api {
            config,
            home: home.into(),
            shutdown,
            auth: Mutex::new(auth),
            secure_cookies,
        }
    }

    pub fn state_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.state)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }
}
