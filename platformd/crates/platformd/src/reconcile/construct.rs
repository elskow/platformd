use super::Reconcile;
use crate::runtime::config::Config;
use crate::runtime::projects::Projects;
use crate::runtime::workloads::StateStore;
use crate::runtime::Dirs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

impl Reconcile {
    pub fn new(config: Config, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config: Arc::new(RwLock::new(Arc::new(config))),
            dry_run: false,
            store: Arc::new(StateStore::new()),
            projects: None,
            applied_publication: Arc::new(Mutex::new(None)),
            serial: Arc::new(Mutex::new(())),
            proxy: None,
        }
    }

    pub fn with_projects(
        config: Config,
        home: impl Into<PathBuf>,
        projects: Arc<Projects>,
    ) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config: Arc::new(RwLock::new(Arc::new(config))),
            dry_run: false,
            store: Arc::new(StateStore::new()),
            projects: Some(projects),
            applied_publication: Arc::new(Mutex::new(None)),
            serial: Arc::new(Mutex::new(())),
            proxy: None,
        }
    }

    pub(super) fn current_config(&self) -> Arc<Config> {
        self.config
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn dry_run(config: Config, home: impl Into<PathBuf>) -> Self {
        let mut reconcile = Reconcile::new(config, home);
        reconcile.dry_run = true;
        reconcile
    }

    pub fn state_path(&self) -> PathBuf {
        self.dirs.state.clone()
    }

    pub(super) fn state_path_ref(&self) -> &std::path::Path {
        &self.dirs.state
    }
}
