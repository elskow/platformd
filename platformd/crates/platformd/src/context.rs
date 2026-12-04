use crate::auth::{Account, AuthState};
use crate::runtime::config::Config;
use crate::runtime::workloads::StateStore;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, RwLock};

pub const SESSION_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

#[derive(Debug, Default)]
pub(crate) struct Written {
    pub accounts: Option<u64>,
    pub sessions: Option<u64>,
    pub audit: Option<u64>,
}

const TRACE_RING: usize = 20;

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

type SpecCache = Mutex<Option<(SpecKey, Result<Arc<[platform_domain::App]>, String>)>>;

fn empty_spec() -> Arc<[platform_domain::App]> {
    Arc::from(Vec::new())
}

/// Identity of the checkout's `apps.yaml`: any rewrite changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpecKey {
    mtime_ns: u64,
    len: u64,
}

impl SpecKey {
    fn of(meta: &std::fs::Metadata) -> Option<Self> {
        let mtime_ns = u64::try_from(
            meta.modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_nanos(),
        )
        .ok()?;
        Some(SpecKey {
            mtime_ns,
            len: meta.len(),
        })
    }
}

pub struct Api {
    pub config: Config,
    pub home: PathBuf,
    pub shutdown: Arc<AtomicBool>,
    interest: Interest,
    pub auth: RwLock<AuthState>,
    pub store: StateStore,

    pub(crate) written: Mutex<Written>,

    pub(crate) traces: Mutex<std::collections::VecDeque<crate::trace::Trace>>,

    spec_cache: SpecCache,

    pub(crate) persist: Mutex<()>,
    pub secure_cookies: bool,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Api")
            .field("config", &self.config)
            .field("home", &self.home)
            .field("shutdown", &self.shutdown)
            .field("auth", &"<opaque>")
            .field("store", &self.store)
            .field("written", &self.written)
            .field("persist", &"<serialiser>")
            .field("traces", &"<ring>")
            .field("interest", &self.interest)
            .field("spec_cache", &"<cache>")
            .field("secure_cookies", &self.secure_cookies)
            .finish()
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
            interest: Interest::default(),
            auth: RwLock::new(auth),
            store: StateStore::new(),
            written: Mutex::new(Written::default()),
            traces: Mutex::new(std::collections::VecDeque::new()),
            spec_cache: Mutex::new(None),
            persist: Mutex::new(()),
            secure_cookies,
        }
    }

    pub fn record_trace(&self, trace: crate::trace::Trace) {
        let Ok(mut traces) = self.traces.lock() else {
            return;
        };
        traces.push_front(trace);
        traces.truncate(TRACE_RING);
    }

    pub fn traces(&self) -> Vec<crate::trace::Trace> {
        self.traces
            .lock()
            .map_or_else(|_| Vec::new(), |traces| traces.iter().cloned().collect())
    }

    pub fn state_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.state)
    }

    pub fn env_root(&self) -> PathBuf {
        self.home.join(&self.config.paths.env_files)
    }

    pub fn accounts_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.accounts)
    }

    pub fn sessions_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.sessions)
    }

    pub fn audit_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.audit)
    }

    pub fn backups_root(&self) -> PathBuf {
        self.home.join(&self.config.paths.backups)
    }

    pub fn history_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.history)
    }

    pub fn registry_auth_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.registry_auth)
    }

    pub fn nginx_status(&self) -> &str {
        self.config.paths.nginx_status.as_str()
    }

    pub fn install_dirs(&self) -> crate::runtime::install::InstallDirs {
        crate::runtime::install::InstallDirs::under_home(&self.home)
    }

    pub fn repo(&self) -> Result<crate::runtime::repo::Repo, crate::runtime::repo::RepoError> {
        crate::runtime::repo::Repo::open(&self.config, &self.home)
    }

    /// The parsed spec, cached by the checkout's identity.
    ///
    /// `GET /api/apps` runs on every console poll; re-reading and re-parsing
    /// the yaml is the bulk of its cost. A checkout always rewrites the file,
    /// so mtime+len catch every change. Failures are cached under the same
    /// key: a broken spec must not be re-parsed per poll either.
    pub fn parsed_spec(&self) -> Result<Arc<[platform_domain::App]>, String> {
        // Before the first checkout, and whenever the file cannot be read, the
        // console shows an empty fleet: the first-run behaviour the page had.
        let Ok(repo) = self.repo() else {
            return Ok(empty_spec());
        };
        let yaml = repo.yaml_path();
        let Ok(meta) = std::fs::metadata(&yaml) else {
            return Ok(empty_spec());
        };
        let Some(key) = SpecKey::of(&meta) else {
            return Ok(empty_spec());
        };
        if let Ok(cache) = self.spec_cache.lock() {
            if let Some((cached, outcome)) = cache.as_ref() {
                if *cached == key {
                    return outcome.clone();
                }
            }
        }
        let outcome = match repo.read() {
            Ok(raw) if raw.trim().is_empty() => Ok(empty_spec()),
            Ok(raw) => platform_domain::parse(&raw)
                .map(Arc::from)
                .map_err(|e| format!("apps.yaml does not parse: {e}")),
            Err(_) => Ok(empty_spec()),
        };
        if let Ok(mut cache) = self.spec_cache.lock() {
            *cache = Some((key, outcome.clone()));
        }
        outcome
    }
}

pub struct Session {
    pub id: String,
    pub account: Account,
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
