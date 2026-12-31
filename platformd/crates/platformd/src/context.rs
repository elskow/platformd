use crate::auth::{Account, AuthState, Role};
use crate::runtime::config::Config;
use crate::runtime::projects::{Fleet, Projects};
use crate::runtime::workloads::StateStore;
use crate::runtime::{Dirs, FleetCache};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

mod branding;
pub use branding::BrandingAsset;
mod dashboard_cache;
mod history_cache;
mod spec_cache;
mod telemetry;
mod traces;
pub(crate) use dashboard_cache::DashboardKey;

/// Requests that read state, counted so the refresh loop can tell a console
/// from a probe: a liveness check must not keep the observation hot.
#[derive(Debug, Default)]
pub struct Interest(AtomicU64);

impl Interest {
    pub fn touch(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn seen(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

pub struct Api {
    live_config: Arc<RwLock<Arc<Config>>>,
    config_path: PathBuf,
    pub home: PathBuf,
    pub dirs: Dirs,
    pub shutdown: Arc<AtomicBool>,
    interest: Interest,
    pub auth: RwLock<AuthState>,
    pub store: Arc<StateStore>,
    pub proxy: crate::proxy::Proxy,
    pub projects: Arc<Projects>,
    pub history: RwLock<crate::history::History>,
    summary_cache: Mutex<Option<(u64, Arc<crate::views::HistorySummary>)>>,
    nginx: Mutex<crate::runtime::metrics::NginxClient>,
    pub(crate) nginx_last: RwLock<Option<crate::runtime::metrics::Nginx>>,
    host_metrics: Mutex<Option<telemetry::HostMetricsCache>>,
    unmanaged: Mutex<Option<telemetry::UnmanagedCache>>,
    spec_file: crate::runtime::spec_file::SpecFile,
    spec_cache: spec_cache::SpecCache,
    dashboard_cache: dashboard_cache::DashboardCache,
    max_connections: AtomicUsize,
    events: tokio::sync::broadcast::Sender<()>,
    shutdown_tx: tokio::sync::watch::Sender<bool>,

    pub(crate) traces: Mutex<std::collections::VecDeque<crate::trace::Trace>>,
    pub spec_lock: Mutex<()>,
    pub settings_lock: Mutex<()>,
    pub registry_auth_lock: Mutex<()>,
    branding_cache: branding::BrandingCache,
    pub(crate) applied_publication: Arc<Mutex<Option<crate::runtime::branding::NginxPublication>>>,
    pub(crate) reconcile_wake: Arc<(Mutex<bool>, std::sync::Condvar)>,
    pub(crate) reconcile_serial: Arc<Mutex<()>>,
    pub daemon_active: Arc<AtomicBool>,

    fleet_cache: FleetCache,

    pub secure_cookies: bool,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Api")
            .field("config", &self.config())
            .field("config_path", &self.config_path)
            .field("home", &self.home)
            .field("dirs", &self.dirs)
            .field("shutdown", &self.shutdown)
            .field("auth", &"<opaque>")
            .field("store", &self.store)
            .field("projects", &"<projects>")
            .field("traces", &"<ring>")
            .field("interest", &self.interest)
            .field("fleet_cache", &"<cache>")
            .field("secure_cookies", &self.secure_cookies)
            .finish_non_exhaustive()
    }
}

impl Api {
    /// A state read happened: this is what keeps the observation cadence hot.
    pub fn note_read(&self) {
        self.interest.touch();
    }

    /// How many state reads have happened, for the refresh gate.
    pub fn reads(&self) -> u64 {
        self.interest.seen()
    }

    pub fn notify_state(&self) {
        let _ = self.events.send(());
    }

    pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<()> {
        self.events.subscribe()
    }

    pub fn signal_shutdown(&self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = self.shutdown_tx.send(true);
        let (lock, cvar) = &*self.reconcile_wake;
        if let Ok(mut dirty) = lock.lock() {
            *dirty = true;
            cvar.notify_all();
        }
    }

    pub fn request_reconcile(&self) -> bool {
        let (lock, cvar) = &*self.reconcile_wake;
        if let Ok(mut dirty) = lock.lock() {
            *dirty = true;
            cvar.notify_all();
        }
        self.daemon_active
            .load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn wait_reconcile_or_timeout(&self, timeout: std::time::Duration) -> bool {
        let (lock, cvar) = &*self.reconcile_wake;
        let Ok(guard) = lock.lock() else {
            std::thread::sleep(timeout);
            return false;
        };
        if *guard {
            let mut dirty = guard;
            *dirty = false;
            return true;
        }
        let Ok((mut dirty, _)) = cvar.wait_timeout(guard, timeout) else {
            return false;
        };
        if *dirty {
            *dirty = false;
            true
        } else {
            false
        }
    }

    pub fn subscribe_shutdown(&self) -> tokio::sync::watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub fn session_ttl_secs(&self) -> u64 {
        self.auth
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .session_ttl_secs
    }

    pub fn new(
        config: Config,
        home: impl Into<PathBuf>,
        shutdown: Arc<AtomicBool>,
        auth: AuthState,
    ) -> Self {
        let home = home.into();
        let config_path = home.join(".config/platformd/config.toml");
        Self::new_with_config_path(config, config_path, home, shutdown, auth)
    }

    pub fn new_with_config_path(
        config: Config,
        config_path: impl Into<PathBuf>,
        home: impl Into<PathBuf>,
        shutdown: Arc<AtomicBool>,
        mut auth: AuthState,
    ) -> Self {
        let secure_cookies = config.api.secure_cookies;
        let max_connections = config.policy.api.max_connections.get();
        let home = home.into();
        let config_path = config_path.into();
        let dirs = Dirs::new(&home, &config.paths);
        let spec_file = crate::runtime::spec_file::SpecFile::open(&config, &home);
        auth.install_files(crate::auth::AuthFiles {
            accounts: dirs.accounts.clone(),
            sessions: dirs.sessions.clone(),
            audit: dirs.audit.clone(),
        });
        let history = crate::history::History::load(&dirs.history);
        let (events, _) = tokio::sync::broadcast::channel(16);
        let (shutdown_tx, _) = tokio::sync::watch::channel(false);
        let reconcile_wake = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let daemon_active = Arc::new(AtomicBool::new(false));
        let projects = Projects::start(&config, &dirs, Arc::clone(&shutdown));
        {
            let wake = Arc::clone(&reconcile_wake);
            let active = Arc::clone(&daemon_active);
            let events = events.clone();
            projects.set_hook(Arc::new(move |change| {
                let _ = events.send(());
                if change == crate::runtime::projects::ProjectChange::FleetChanged
                    && active.load(std::sync::atomic::Ordering::Acquire)
                {
                    if let Ok(mut dirty) = wake.0.lock() {
                        *dirty = true;
                        wake.1.notify_all();
                    }
                }
            }));
        }
        Api {
            live_config: Arc::new(RwLock::new(Arc::new(config))),
            config_path,
            home,
            dirs,
            shutdown,
            interest: Interest::default(),
            auth: RwLock::new(auth),
            store: Arc::new(StateStore::new()),
            proxy: crate::proxy::Proxy::new(),
            projects,
            history: RwLock::new(history),
            summary_cache: Mutex::new(None),
            nginx: Mutex::new(crate::runtime::metrics::NginxClient::new()),
            nginx_last: RwLock::new(None),
            host_metrics: Mutex::new(None),
            unmanaged: Mutex::new(None),
            spec_file,
            spec_cache: spec_cache::SpecCache::default(),
            dashboard_cache: dashboard_cache::DashboardCache::default(),
            max_connections: AtomicUsize::new(max_connections),
            events,
            shutdown_tx,
            traces: Mutex::new(std::collections::VecDeque::new()),
            spec_lock: Mutex::new(()),
            settings_lock: Mutex::new(()),
            registry_auth_lock: Mutex::new(()),
            branding_cache: branding::BrandingCache::default(),
            applied_publication: Arc::new(Mutex::new(None)),
            reconcile_wake,
            reconcile_serial: Arc::new(Mutex::new(())),
            daemon_active,
            fleet_cache: FleetCache::default(),
            secure_cookies,
        }
    }

    pub fn config(&self) -> Arc<Config> {
        self.live_config
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn shared_config(&self) -> Arc<RwLock<Arc<Config>>> {
        Arc::clone(&self.live_config)
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub fn host_config_summary(&self) -> crate::runtime::settings::HostConfigSummary {
        crate::runtime::settings::HostConfigSummary::from_config(&self.config(), &self.config_path)
    }

    pub fn apply_config(&self, updated: Config) {
        self.branding_cache.invalidate();
        self.projects.apply_config(&updated);
        if let Ok(mut auth) = self.auth.write() {
            auth.allow_registration = updated.api.allow_registration;
            auth.session_ttl_secs = updated
                .api
                .session_ttl_secs
                .unwrap_or(crate::runtime::settings::DEFAULT_SESSION_TTL_SECS);
        }
        self.max_connections
            .store(updated.policy.api.max_connections.get(), Ordering::Relaxed);
        *self
            .live_config
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(updated);
        self.notify_state();
    }

    pub fn max_connections(&self) -> usize {
        self.max_connections.load(Ordering::Relaxed)
    }

    pub fn state_path(&self) -> PathBuf {
        self.dirs.state.clone()
    }

    pub fn state_path_ref(&self) -> &std::path::Path {
        &self.dirs.state
    }

    pub fn env_root(&self) -> PathBuf {
        self.dirs.env_files.clone()
    }

    pub fn accounts_path(&self) -> PathBuf {
        self.dirs.accounts.clone()
    }

    pub fn sessions_path(&self) -> PathBuf {
        self.dirs.sessions.clone()
    }

    pub fn audit_path(&self) -> PathBuf {
        self.dirs.audit.clone()
    }

    pub fn backups_root(&self) -> PathBuf {
        self.dirs.backups.clone()
    }

    pub fn history_path(&self) -> PathBuf {
        self.dirs.history.clone()
    }

    pub fn registry_auth_path(&self) -> PathBuf {
        self.dirs.registry_auth.clone()
    }

    pub fn github_settings_path(&self) -> PathBuf {
        self.dirs.github.clone()
    }

    pub fn ports_tbl_path(&self) -> PathBuf {
        self.dirs.ports_tbl.clone()
    }

    pub fn snapshot_path(&self) -> PathBuf {
        self.dirs.snapshot.clone()
    }

    pub fn helper_socket_path(&self) -> PathBuf {
        self.dirs.helper_socket.clone()
    }

    pub fn nginx_status(&self) -> String {
        self.config().paths.nginx_status.clone()
    }

    pub fn nginx_metrics(&self) -> Option<crate::runtime::metrics::Nginx> {
        let status = self.nginx_status();
        let value = self
            .nginx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .fetch(&status);
        if let Ok(mut last) = self.nginx_last.write() {
            *last = value;
        }
        value
    }

    pub fn cached_nginx(&self) -> Option<crate::runtime::metrics::Nginx> {
        *self
            .nginx_last
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn install_dirs(&self) -> crate::runtime::install::InstallDirs {
        crate::runtime::install::InstallDirs::from_config(&self.dirs.home, &self.dirs.env_files)
    }

    pub fn spec_file(&self) -> crate::runtime::spec_file::SpecFile {
        self.spec_file.clone()
    }

    pub fn fleet(&self) -> Result<Arc<Fleet>, String> {
        let config = self.config();
        self.fleet_cache.get(
            &self.spec_file,
            &self.projects,
            config.policy.fleet,
            config.policy.projects,
        )
    }
}

#[derive(Clone, Debug)]
pub struct SessionAccount {
    pub username: String,
    pub role: Role,
    pub created_at: u64,
}

impl SessionAccount {
    pub(crate) fn from_account(account: &Account) -> Self {
        SessionAccount {
            username: account.username.clone(),
            role: account.role,
            created_at: account.created_at,
        }
    }

    pub fn can_view(&self) -> bool {
        self.role.can_view()
    }

    pub fn can_operate(&self) -> bool {
        self.role.can_operate()
    }

    pub fn can_administer_users(&self) -> bool {
        self.role.can_administer_users()
    }
}

#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub account: SessionAccount,
    pub csrf: String,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("id", &"<redacted>")
            .field("account", &"<redacted>")
            .field("csrf", &"<redacted>")
            .finish()
    }
}
