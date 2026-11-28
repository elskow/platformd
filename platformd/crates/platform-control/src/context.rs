use crate::auth::{Account, AuthState};
use crate::views::Nav;
use platform_runtime::config::Config;
use platform_runtime::workloads::StateStore;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub const SESSION_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

pub struct Api {
    pub config: Config,
    pub home: PathBuf,
    pub shutdown: Arc<AtomicBool>,
    pub auth: Mutex<AuthState>,
    pub store: StateStore,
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
            store: StateStore::new(),
            secure_cookies,
        }
    }

    pub fn state_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.state)
    }

    pub fn env_root(&self) -> PathBuf {
        self.home.join(&self.config.paths.env_files)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }
}

pub struct Session {
    pub id: String,
    pub account: Account,
    pub csrf: String,
}

impl Session {
    pub fn nav(&self, active: &'static str) -> Nav {
        Nav::for_account(&self.account, self.csrf.clone(), active)
    }
}
