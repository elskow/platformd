use crate::auth::{Account, AuthState};
use crate::runtime::config::Config;
use crate::runtime::workloads::StateStore;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, RwLock};

pub const SESSION_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

/// Revisions last written to disk, per state component.
///
/// Lives on the `Api` rather than in a global: a server that rotates homes, or a
/// test process with many `Api` values, would otherwise leak one entry per home.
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

type SpecCache = Mutex<Option<(u64, u64, Arc<Vec<platform_domain::App>>)>>;

pub struct Api {
    pub config: Config,
    pub home: PathBuf,
    pub shutdown: Arc<AtomicBool>,
    pub interest: Interest,
    pub auth: RwLock<AuthState>,
    pub store: StateStore,
    /// Revisions of each store last written to disk; see `persist_locked`.
    pub(crate) written: Mutex<Written>,
    /// The last few business operations, newest first.
    pub(crate) traces: Mutex<std::collections::VecDeque<crate::trace::Trace>>,
    /// Serialises persistence. State is snapshotted under the auth read lock and
    /// written under this one, so a write never blocks readers and two writers
    /// cannot interleave their files.

    spec_cache: SpecCache,

    pub(crate) persist: Mutex<()>,
    pub secure_cookies: bool,
}

// `auth` holds password hashes and live session tokens, so it is deliberately
// opaque here: this impl exists to keep the type nameable in debug output, not
// to dump the auth state.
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

    /// Keep the last `TRACE_RING` operations for the diagnostics endpoint.
    pub fn record_trace(&self, trace: crate::trace::Trace) {
        let Ok(mut traces) = self.traces.lock() else {
            return;
        };
        traces.push_front(trace);
        traces.truncate(TRACE_RING);
    }

    /// Recent operations, newest first.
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

    /// The unit/last-good directory layout under this node's home.
    pub fn install_dirs(&self) -> crate::runtime::install::InstallDirs {
        crate::runtime::install::InstallDirs::under_home(&self.home)
    }

    /// The apps.yaml source: a git checkout, or the home directory itself.
    pub fn repo(&self) -> Result<crate::runtime::repo::Repo, crate::runtime::repo::RepoError> {
        crate::runtime::repo::Repo::open(&self.config, &self.home)
    }

    /// The parsed spec, cached by the checkout's mtime and size.
    ///
    /// `GET /api/apps` runs on every console poll; re-reading and re-parsing
    /// the yaml is the bulk of its cost. A checkout always rewrites the file,
    /// so mtime+len catch every change.
    pub fn parsed_spec(&self) -> Option<Arc<Vec<platform_domain::App>>> {
        let repo = self.repo().ok()?;
        let yaml = repo.yaml_path();
        let meta = std::fs::metadata(&yaml).ok()?;
        let mtime = u64::try_from(
            meta.modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_nanos(),
        )
        .ok()?;
        let key = (mtime, meta.len());
        if let Ok(cache) = self.spec_cache.lock() {
            if let Some((cached_mtime, cached_len, apps)) = cache.as_ref() {
                if (*cached_mtime, *cached_len) == key {
                    return Some(Arc::clone(apps));
                }
            }
        }
        let raw = repo.read().ok()?;
        let apps = Arc::new(platform_domain::parse(&raw).ok()?);
        if let Ok(mut cache) = self.spec_cache.lock() {
            *cache = Some((key.0, key.1, Arc::clone(&apps)));
        }
        Some(apps)
    }
}

pub struct Session {
    pub id: String,
    pub account: Account,
    pub csrf: String,
}

// The CSRF token must never reach a log line, and `Account` derives a `Debug`
// that prints its password hash, so both are redacted here instead of derived.
impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("id", &"<redacted>")
            .field("account", &"<redacted>")
            .field("csrf", &"<redacted>")
            .finish()
    }
}
