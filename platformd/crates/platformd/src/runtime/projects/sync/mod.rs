mod project;
mod view;
mod worker;

use crate::runtime::config::{Config, Retention};
use crate::runtime::spec_file::SpecFile;
use crate::runtime::Dirs;
use platform_domain::{parse_fleet, FleetSpec, Limits, Name, ProjectSource, QuotaDefaults};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, RwLock, Weak};
use std::time::Duration;

use super::build::{BuildKey, BuildRecord, BuildStore, BuildSubscription};
use super::builder::Builder;
use super::cache::{Cache, CachedProject, Fingerprint, ProjectKey, ProjectStatus};
use super::convert::PreviewApp;
use super::github::{Github, GithubSettings};
use super::merge::{merge, Fleet, MergeError};
use super::nix::Nix;
use super::nix_gc::{self, NixGcRecord, NixGcReport, NixGcView};
pub use worker::ProjectChange;
use worker::{worker_loop, DeliveryRing, Job};

pub type ChangeHook = Arc<dyn Fn(ProjectChange) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetStateKey {
    pub projects: Vec<ProjectKey>,
    pub builds: Vec<(Name, Fingerprint)>,
}

#[derive(Debug, Clone)]
pub(super) struct ProjectRuntime {
    pub(super) nix: Nix,
    pub(super) builder: Builder,
    pub(super) poll: Duration,
    pub(super) defaults: QuotaDefaults,
    pub(super) enforce_limits: bool,
    pub(super) retention: Retention,
}

pub struct Projects {
    pub(super) cache: Cache,
    pub(super) github: Github,
    runtime: RwLock<ProjectRuntime>,
    nix_bin: String,
    podman_bin: String,
    max_contract_bytes: usize,
    manage_systemd: bool,
    pub(super) builds: Arc<BuildStore>,
    pub(super) publish_lock: Arc<Mutex<()>>,
    pub(super) github_path: PathBuf,
    pub(super) registry_auth: PathBuf,
    pub(super) home: PathBuf,
    pub(super) spec: SpecFile,
    queue: Mutex<BTreeSet<Job>>,
    active: Mutex<Option<Job>>,
    pub(super) idle: Condvar,
    pub(super) shutdown: Arc<AtomicBool>,
    pub(super) worker_running: AtomicBool,
    weak: OnceLock<Weak<Projects>>,
    hook: Mutex<Option<ChangeHook>>,
    deliveries: Mutex<DeliveryRing>,
    view_cache: Mutex<BTreeMap<Name, view::ViewEntry>>,
}

impl std::fmt::Debug for Projects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Projects")
            .field("cache", &self.cache)
            .field("builds", &self.builds)
            .finish_non_exhaustive()
    }
}

impl Projects {
    pub fn start(config: &Config, dirs: &Dirs, shutdown: Arc<AtomicBool>) -> Arc<Self> {
        Self::start_with(config, dirs, shutdown, Github::new())
    }

    pub fn start_with(
        config: &Config,
        dirs: &Dirs,
        shutdown: Arc<AtomicBool>,
        github: Github,
    ) -> Arc<Self> {
        let root = dirs
            .state
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("projects");
        let builds = Arc::new(BuildStore::new(
            root.join("builds"),
            config.projects.max_build_log_bytes,
        ));
        builds.recover(crate::unix_now());
        let rt = ProjectRuntime {
            nix: Nix::from_app_config(config),
            builder: Builder::from_app_config(config),
            poll: Duration::from_secs(config.projects.poll_interval_secs.clamp(60, 3600)),
            defaults: config.policy.projects,
            enforce_limits: config.policy.fleet.enforce_limits,
            retention: config.retention,
        };
        let projects = Arc::new(Projects {
            cache: Cache::new(root),
            github,
            runtime: RwLock::new(rt),
            nix_bin: config.projects.nix_bin.clone(),
            podman_bin: config.projects.podman_bin.clone(),
            max_contract_bytes: config.projects.max_contract_bytes,
            manage_systemd: config.manage_systemd,
            builds,
            publish_lock: Arc::new(Mutex::new(())),
            github_path: dirs.github.clone(),
            registry_auth: dirs.registry_auth.clone(),
            home: dirs.home.clone(),
            spec: SpecFile::open(config, &dirs.home),
            queue: Mutex::new(BTreeSet::new()),
            active: Mutex::new(None),
            idle: Condvar::new(),
            shutdown,
            worker_running: AtomicBool::new(false),
            weak: OnceLock::new(),
            hook: Mutex::new(None),
            deliveries: Mutex::new(DeliveryRing::default()),
            view_cache: Mutex::new(BTreeMap::new()),
        });
        let _ = projects.weak.set(Arc::downgrade(&projects));
        projects
    }

    pub(super) fn runtime(&self) -> ProjectRuntime {
        self.runtime
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn apply_config(&self, config: &Config) {
        let mut effective = config.clone();
        effective.projects.nix_bin.clone_from(&self.nix_bin);
        effective.projects.podman_bin.clone_from(&self.podman_bin);
        effective.projects.max_contract_bytes = self.max_contract_bytes;
        effective.manage_systemd = self.manage_systemd;
        let next = ProjectRuntime {
            nix: Nix::from_app_config(&effective),
            builder: Builder::from_app_config(&effective),
            poll: Duration::from_secs(effective.projects.poll_interval_secs.clamp(60, 3600)),
            defaults: effective.policy.projects,
            enforce_limits: effective.policy.fleet.enforce_limits,
            retention: effective.retention,
        };
        *self.runtime.write().unwrap_or_else(PoisonError::into_inner) = next;
        self.builds
            .set_max_log_bytes(effective.projects.max_build_log_bytes);
    }

    pub fn set_hook(&self, hook: ChangeHook) {
        *self.hook.lock().unwrap_or_else(PoisonError::into_inner) = Some(hook);
    }

    pub(super) fn changed(&self, kind: ProjectChange) {
        let hook = self
            .hook
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(hook) = hook {
            hook(kind);
        }
    }

    pub fn poll(&self, now: u64) {
        if let Ok(raw) = self.spec.read() {
            if let Ok(fleet) = parse_fleet(&raw) {
                self.request_due_projects(now, &fleet);
            }
        }
        self.poll_retention(now);
    }

    pub fn poll_fleet(&self, now: u64, fleet: &FleetSpec) {
        self.request_due_projects(now, fleet);
        self.poll_retention(now);
    }

    fn request_due_projects(&self, now: u64, fleet: &FleetSpec) {
        let rt = self.runtime();
        let interval = rt.poll.as_secs();
        let active_job = self
            .active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for project in &fleet.projects {
            if active_job.as_ref() == Some(&Job::Project(project.name.clone())) {
                continue;
            }
            let status = self.cache.status(&project.name);
            let due =
                status.last_attempt == 0 || now >= status.last_attempt.saturating_add(interval);
            if due {
                self.request(project.name.as_str());
            }
        }
    }

    fn poll_retention(&self, now: u64) {
        let rt = self.runtime();
        if !rt.retention.nix {
            return;
        }
        let stamp_path = self.builds.gc_stamp_path();
        let last_gc = nix_gc::read_last_gc(&stamp_path);
        if last_gc == 0 {
            nix_gc::write_last_gc(&stamp_path, now);
        } else if now >= last_gc.saturating_add(rt.retention.nix_gc_interval_secs.max(60)) {
            self.request_nix_gc();
        }
    }

    pub fn request(&self, name: &str) {
        let Ok(parsed) = Name::new(name) else {
            return;
        };
        self.enqueue(Job::Project(parsed));
    }

    pub fn request_nix_gc(&self) {
        self.enqueue(Job::NixGc);
    }

    pub fn run_nix_gc(&self, now: u64) -> NixGcReport {
        let rt = self.runtime();
        let interval = rt.retention.nix_gc_interval_secs.max(60);
        let report = nix_gc::run(
            rt.builder.nix(),
            rt.retention.nix_gc_max_mib,
            &self.home,
            interval,
            now,
        );
        nix_gc::write_last_gc(&self.builds.gc_stamp_path(), now);
        nix_gc::write_record(
            &self.builds.gc_record_path(),
            &NixGcRecord::from_report(&report, now),
        );
        self.changed(ProjectChange::UiOnly);
        report
    }

    pub fn nix_gc_status(&self) -> NixGcView {
        let running = self
            .active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            == Some(&Job::NixGc);
        let queued = self.lock_queue().contains(&Job::NixGc);
        let last = nix_gc::read_record(&self.builds.gc_record_path());
        NixGcView {
            running,
            queued,
            last,
        }
    }

    fn enqueue(&self, job: Job) {
        let inserted = self.lock_queue().insert(job);
        if inserted {
            self.idle.notify_one();
            self.ensure_worker();
        }
    }

    pub fn status(&self, name: &Name) -> ProjectStatus {
        self.cache.status(name)
    }

    pub fn cached(&self, name: &Name) -> Option<Arc<CachedProject>> {
        self.cache.read_shared(name).ok().flatten()
    }

    pub fn build(&self, name: &Name) -> BuildRecord {
        self.builds.record(&BuildKey::Project(name.clone()))
    }

    pub fn subscribe_build(&self, key: &BuildKey, build_id: &str) -> Option<BuildSubscription> {
        self.builds.subscribe(key, build_id)
    }

    pub fn remove(&self, name: &Name) -> Result<(), String> {
        let _publish = self.lock_publish();
        self.cache.remove(name)?;
        self.builds.remove(&BuildKey::Project(name.clone()));
        self.changed(ProjectChange::FleetChanged);
        Ok(())
    }

    pub fn github(&self) -> &Github {
        &self.github
    }

    pub fn merge(
        &self,
        spec: FleetSpec,
        limits: Limits,
        quota: QuotaDefaults,
    ) -> Result<Fleet, MergeError> {
        merge(spec, &self.cache, limits, quota)
    }

    pub fn names(&self, project: &Name) -> Vec<Name> {
        self.cache.names(project)
    }

    pub fn keys(&self, projects: &[Name]) -> Vec<ProjectKey> {
        self.cache.keys(projects)
    }

    pub fn fleet_keys(&self, project_names: &[Name]) -> FleetStateKey {
        FleetStateKey {
            projects: self.cache.keys(project_names),
            builds: self.builds.keys_for(project_names),
        }
    }

    pub fn state_revision(&self) -> (u64, u64) {
        (self.cache.revision(), self.builds.revision())
    }

    pub fn sync(&self, name: &str) -> Result<(), String> {
        let now = crate::unix_now();
        match self.sync_inner(name, now) {
            Ok(()) => Ok(()),
            Err(message) => {
                self.record_error(name, now, &message);
                self.changed(ProjectChange::UiOnly);
                Err(message)
            }
        }
    }

    pub fn evaluate(&self, source: &ProjectSource) -> Result<Vec<PreviewApp>, Vec<String>> {
        self.evaluate_inner(source).map_err(|message| vec![message])
    }

    pub fn reapply_overrides(&self, name: &Name) -> Result<(), String> {
        self.reapply_overrides_inner(name)
    }

    pub fn settings(&self) -> Result<Option<GithubSettings>, String> {
        Github::load(&self.github_path)
    }

    pub fn save_settings(&self, settings: &GithubSettings) -> Result<(), String> {
        Github::save(&self.github_path, settings)?;
        self.github.clear_tokens();
        Ok(())
    }

    pub fn projects_for_repo_branch(&self, repo: &str, branch: &str) -> Result<Vec<Name>, String> {
        let raw = self.spec.read().map_err(|error| error.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|error| error.to_string())?;
        Ok(fleet
            .projects
            .into_iter()
            .filter(|project| {
                project.repo.as_str().eq_ignore_ascii_case(repo) && project.branch == branch
            })
            .map(|project| project.name)
            .collect())
    }

    pub fn accept_delivery(&self, id: &str) -> bool {
        self.deliveries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .accept(id)
    }

    pub(crate) fn lock_publish(&self) -> MutexGuard<'_, ()> {
        self.publish_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn published_images(&self) -> BTreeSet<String> {
        self.cache.published_images()
    }

    pub(crate) fn podman_bin(&self) -> &str {
        &self.podman_bin
    }

    fn ensure_worker(&self) {
        if self.shutdown.load(Ordering::Relaxed) {
            return;
        }
        let Some(weak) = self.weak.get() else {
            return;
        };
        if self
            .worker_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let weak = Weak::clone(weak);
        if std::thread::Builder::new()
            .name("platformd-projects".to_string())
            .spawn(move || worker_loop(weak))
            .is_err()
        {
            self.worker_running.store(false, Ordering::Release);
        }
    }

    fn lock_queue(&self) -> MutexGuard<'_, BTreeSet<Job>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
