use crate::runtime::config::Config;
use crate::runtime::spec_file::SpecFile;
use crate::runtime::{registry_auth, Dirs, Ports};
use platform_domain::{
    parse_fleet, render, validate_with, App, FleetSpec, Limits, Name, ProjectSource, QuotaDefaults,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;

use super::cache::{Cache, CachedProject, ProjectKey, ProjectStatus};
use super::contract::ProjectContract;
use super::convert::convert;
use super::github::{Github, GithubSettings};
use super::images::{pin_contract, PinMode};
use super::merge::{merge, Fleet, MergeError};
use super::nix::Nix;
use super::ports::PortAllocator;

const NOT_CONFIGURED: &str = "the GitHub App is not configured";
const NO_INSTALLATION: &str = "the GitHub App installation is not selected";

#[derive(Debug)]
pub struct Projects {
    cache: Cache,
    github: Github,
    nix: Nix,
    github_path: PathBuf,
    registry_auth: PathBuf,
    ports_tbl: PathBuf,
    spec: SpecFile,
    poll: Duration,
    defaults: QuotaDefaults,
    queue: Mutex<BTreeSet<String>>,
    idle: Condvar,
    shutdown: Arc<AtomicBool>,
    worker_running: AtomicBool,
    weak: OnceLock<Weak<Projects>>,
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
        let projects = Arc::new(Projects {
            cache: Cache::new(root),
            github,
            nix: Nix::from_config(&config.projects),
            github_path: dirs.github.clone(),
            registry_auth: dirs.registry_auth.clone(),
            ports_tbl: dirs.ports_tbl.clone(),
            spec: SpecFile::open(config, &dirs.home),
            poll: Duration::from_secs(config.projects.poll_interval_secs.clamp(60, 3600)),
            defaults: config.policy.projects,
            queue: Mutex::new(BTreeSet::new()),
            idle: Condvar::new(),
            shutdown,
            worker_running: AtomicBool::new(false),
            weak: OnceLock::new(),
        });
        let _ = projects.weak.set(Arc::downgrade(&projects));
        projects
    }

    pub fn poll(&self, now: u64) {
        let Ok(raw) = self.spec.read() else {
            return;
        };
        let Ok(fleet) = parse_fleet(&raw) else {
            return;
        };
        let interval = self.poll.as_secs();
        for project in &fleet.projects {
            let status = self.cache.status(&project.name);
            let due =
                status.last_attempt == 0 || now >= status.last_attempt.saturating_add(interval);
            if due {
                self.request(project.name.as_str());
            }
        }
    }

    pub fn request(&self, name: &str) {
        let inserted = self.lock_queue().insert(name.to_string());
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

    pub fn remove(&self, name: &Name) -> Result<(), String> {
        self.cache.remove(name)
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

    pub fn sync(&self, name: &str) -> Result<(), String> {
        let now = crate::unix_now();
        match self.sync_inner(name, now) {
            Ok(()) => Ok(()),
            Err(message) => {
                self.record_error(name, now, &message);
                Err(message)
            }
        }
    }

    pub fn evaluate(&self, source: &ProjectSource) -> Result<Vec<App>, Vec<String>> {
        self.evaluate_inner(source).map_err(|message| vec![message])
    }

    pub fn settings(&self) -> Result<Option<GithubSettings>, String> {
        Github::load(&self.github_path)
    }

    pub fn save_settings(&self, settings: &GithubSettings) -> Result<(), String> {
        Github::save(&self.github_path, settings)?;
        self.github.clear_tokens();
        Ok(())
    }

    fn sync_inner(&self, name: &str, now: u64) -> Result<(), String> {
        let raw = self.spec.read().map_err(|error| error.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|error| error.to_string())?;
        let Some(source) = fleet
            .projects
            .into_iter()
            .find(|project| project.name.as_str() == name)
        else {
            if let Ok(parsed) = Name::new(name) {
                self.cache.remove(&parsed)?;
            }
            return Ok(());
        };
        let settings =
            Github::load(&self.github_path)?.ok_or_else(|| NOT_CONFIGURED.to_string())?;
        let installation = settings
            .installation_id
            .ok_or_else(|| NO_INSTALLATION.to_string())?;
        let token = self
            .github
            .token(&settings, installation)
            .map_err(|error| error.to_string())?;
        let commit = self
            .github
            .resolve_branch(
                &settings,
                installation,
                source.repo.as_str(),
                &source.branch,
            )
            .map_err(|error| error.to_string())?;
        if let Some(old) = self.cache.read_shared(&source.name)? {
            if old.commit == commit {
                return self.reuse(&source, old.as_ref(), now);
            }
        }
        self.refresh(&source, &token, &commit, now)
    }

    fn reuse(&self, source: &ProjectSource, old: &CachedProject, now: u64) -> Result<(), String> {
        let raw: ProjectContract = serde_json::from_value(old.contract.clone())
            .map_err(|error| format!("{}: cached contract: {error}", source.name))?;
        let fully_pinned = raw
            .apps
            .keys()
            .all(|component| old.pinned_images.contains_key(component));
        let digest_only = raw.apps.values().all(|app| app.image.contains('@'));
        if fully_pinned && digest_only {
            return self.write_success(&source.name, now, &old.commit, Some(old.evaluated_at));
        }
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let mut contract = raw;
        pin_contract(&mut contract, &auth, PinMode::Fresh).map_err(|error| error.to_string())?;
        let (_, apps_yaml) = self.build_apps(source, &contract)?;
        let cached = CachedProject {
            contract: old.contract.clone(),
            pinned_images: pinned_images(&contract),
            apps_yaml,
            commit: old.commit.clone(),
            nar_hash: old.nar_hash.clone(),
            evaluated_at: now,
        };
        self.cache.write(&source.name, &cached)?;
        self.write_success(&source.name, now, &cached.commit, Some(now))
    }

    fn refresh(
        &self,
        source: &ProjectSource,
        token: &str,
        commit: &str,
        now: u64,
    ) -> Result<(), String> {
        let resolved = self
            .nix
            .resolve(&source.repo, &source.path, commit, Some(token))
            .map_err(|error| error.to_string())?;
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let mut contract = resolved.contract.clone();
        pin_contract(&mut contract, &auth, PinMode::Fresh).map_err(|error| error.to_string())?;
        let (_, apps_yaml) = self.build_apps(source, &contract)?;
        let raw = serde_json::to_value(&resolved.contract).map_err(|error| error.to_string())?;
        let cached = CachedProject {
            contract: raw,
            pinned_images: pinned_images(&contract),
            apps_yaml,
            commit: resolved.commit.clone(),
            nar_hash: resolved.nar_hash.clone(),
            evaluated_at: now,
        };
        self.cache.write(&source.name, &cached)?;
        self.write_success(&source.name, now, &resolved.commit, Some(now))
    }

    fn evaluate_inner(&self, source: &ProjectSource) -> Result<Vec<App>, String> {
        let settings =
            Github::load(&self.github_path)?.ok_or_else(|| NOT_CONFIGURED.to_string())?;
        let installation = settings
            .installation_id
            .ok_or_else(|| NO_INSTALLATION.to_string())?;
        let token = self
            .github
            .token(&settings, installation)
            .map_err(|error| error.to_string())?;
        let commit = self
            .github
            .resolve_branch(
                &settings,
                installation,
                source.repo.as_str(),
                &source.branch,
            )
            .map_err(|error| error.to_string())?;
        let resolved = self
            .nix
            .resolve(&source.repo, &source.path, &commit, Some(&token))
            .map_err(|error| error.to_string())?;
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let mut contract = resolved.contract;
        pin_contract(&mut contract, &auth, PinMode::Cached).map_err(|error| error.to_string())?;
        let (apps, _) = self.build_apps(source, &contract)?;
        Ok(apps)
    }

    fn build_apps(
        &self,
        source: &ProjectSource,
        contract: &ProjectContract,
    ) -> Result<(Vec<App>, String), String> {
        let raw = self.spec.read().map_err(|error| error.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|error| error.to_string())?;
        let ports = Ports::load(&self.ports_tbl).map_err(|error| error.to_string())?;
        let mut reserved_ports: Vec<u16> = fleet.apps.iter().map(|app| app.port.get()).collect();
        for other in &fleet.projects {
            if other.name == source.name {
                continue;
            }
            if let Ok(Some(cached)) = self.cache.apps(&other.name) {
                reserved_ports.extend(cached.apps.iter().map(|app| app.port.get()));
            }
        }
        let mut allocator = PortAllocator::new(&ports, reserved_ports);
        let apps = convert(source, contract, &mut allocator).map_err(|error| error.to_string())?;
        let quota = source.quota(self.defaults);
        let max_apps = NonZeroUsize::new(quota.apps)
            .ok_or_else(|| format!("{}: quota_apps must be at least 1", source.name))?;
        let apps = validate_with(
            apps,
            Limits {
                max_apps,
                budget_mib: quota.mib,
            },
        )
        .map_err(|error| error.to_string())?;
        let yaml = render(&apps);
        Ok((apps, yaml))
    }

    fn write_success(
        &self,
        name: &Name,
        now: u64,
        commit: &str,
        evaluated_at: Option<u64>,
    ) -> Result<(), String> {
        self.cache.write_status(
            name,
            &ProjectStatus {
                last_attempt: now,
                last_error: None,
                commit: Some(commit.to_string()),
                evaluated_at,
            },
        )
    }

    fn record_error(&self, name: &str, now: u64, message: &str) {
        let Ok(parsed) = Name::new(name) else {
            return;
        };
        let previous = self.cache.status(&parsed);
        let status = ProjectStatus {
            last_attempt: now,
            last_error: Some(message.to_string()),
            commit: previous.commit,
            evaluated_at: previous.evaluated_at,
        };
        let _ = self.cache.write_status(&parsed, &status);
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

    fn lock_queue(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct WorkerGuard(Weak<Projects>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if let Some(projects) = self.0.upgrade() {
            projects.worker_running.store(false, Ordering::Release);
        }
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the worker owns the weak handle so the thread can outlive the caller"
)]
fn worker_loop(weak: Weak<Projects>) {
    let _guard = WorkerGuard(Weak::clone(&weak));
    loop {
        let Some(projects) = weak.upgrade() else {
            return;
        };
        if projects.shutdown.load(Ordering::Relaxed) {
            return;
        }
        let name = {
            let mut queue = projects.lock_queue();
            while queue.is_empty() {
                if projects.shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let waited = projects
                    .idle
                    .wait_timeout(queue, Duration::from_secs(1))
                    .unwrap_or_else(PoisonError::into_inner);
                queue = waited.0;
            }
            queue.pop_first()
        };
        if let Some(name) = name {
            let _ = projects.sync(&name);
        }
    }
}

fn pinned_images(contract: &ProjectContract) -> BTreeMap<String, String> {
    contract
        .apps
        .iter()
        .map(|(component, app)| (component.clone(), app.image.clone()))
        .collect()
}
