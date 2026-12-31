use platform_domain::{App, Name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

static CACHE_WRITES: AtomicU64 = AtomicU64::new(0);

use super::contract::ProjectContract;

pub type Fingerprint = (u64, u64);
pub type ProjectKey = (Name, Fingerprint, Fingerprint);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedProject {
    pub contract: serde_json::Value,
    pub pinned_images: BTreeMap<String, String>,
    pub apps_yaml: String,
    pub commit: String,
    pub nar_hash: Option<String>,
    pub evaluated_at: u64,
}

impl CachedProject {
    pub fn contract(&self) -> Result<ProjectContract, String> {
        let mut contract: ProjectContract = serde_json::from_value(self.contract.clone())
            .map_err(|error| format!("cached contract: {error}"))?;
        for (component, image) in &self.pinned_images {
            let app = contract
                .apps
                .get_mut(component)
                .ok_or_else(|| format!("cached contract has no component {component}"))?;
            app.image = Some(image.clone());
            app.build = None;
        }
        for (component, app) in &contract.apps {
            if app.image.is_none() || app.build.is_some() {
                return Err(format!(
                    "cached contract has unresolved build component {component}"
                ));
            }
        }
        contract.validate().map_err(|error| error.to_string())?;
        Ok(contract)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ProjectStatus {
    pub last_attempt: u64,
    pub last_error: Option<String>,
    pub commit: Option<String>,
    pub evaluated_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CachedApps {
    pub apps: Vec<App>,
    pub commit: String,
}

#[derive(Debug)]
struct Entry<T> {
    fingerprint: Fingerprint,
    value: Arc<T>,
}

#[derive(Debug, Default)]
struct Memory {
    projects: BTreeMap<Name, Entry<CachedProject>>,
    statuses: BTreeMap<Name, Entry<ProjectStatus>>,
}

#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
    memory: Arc<RwLock<Memory>>,
    revision: Arc<AtomicU64>,
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Cache {
            root,
            memory: Arc::new(RwLock::new(Memory::default())),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    fn note_write(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        CACHE_WRITES.fetch_add(1, Ordering::Relaxed);
    }

    pub fn revision(&self) -> u64 {
        self.revision
            .load(Ordering::Relaxed)
            .wrapping_add(CACHE_WRITES.load(Ordering::Relaxed))
    }

    pub fn read(&self, name: &Name) -> Result<Option<CachedProject>, String> {
        Ok(self.read_shared(name)?.map(|cached| (*cached).clone()))
    }

    pub fn read_shared(&self, name: &Name) -> Result<Option<Arc<CachedProject>>, String> {
        let path = self.cache_path(name);
        let stamp = fingerprint(&path);
        if stamp != (0, 0) {
            if let Some(value) = self.cached_project(name, stamp) {
                return Ok(Some(value));
            }
        }
        let Some((stamp, value)) = read_file_json::<CachedProject>(&path)? else {
            self.evict_project(name);
            return Ok(None);
        };
        let value = Arc::new(value);
        let path_stamp = fingerprint(&path);
        let mut memory = self.memory_write();
        if let Some(existing) = memory.projects.get(name) {
            if existing.fingerprint == path_stamp {
                return Ok(Some(Arc::clone(&existing.value)));
            }
        }
        memory.projects.insert(
            name.clone(),
            Entry {
                fingerprint: stamp,
                value: Arc::clone(&value),
            },
        );
        self.note_write();
        Ok(Some(value))
    }

    pub fn write(&self, name: &Name, cached: &CachedProject) -> Result<(), String> {
        let path = self.cache_path(name);
        write_json(&path, cached)?;
        let stamp = fingerprint(&path);
        self.memory_write().projects.insert(
            name.clone(),
            Entry {
                fingerprint: stamp,
                value: Arc::new(cached.clone()),
            },
        );
        self.note_write();
        Ok(())
    }

    pub fn status(&self, name: &Name) -> ProjectStatus {
        let path = self.status_path(name);
        let stamp = fingerprint(&path);
        if stamp == (0, 0) {
            if self.memory_write().statuses.remove(name).is_some() {
                self.note_write();
            }
            return ProjectStatus::default();
        }
        if let Some(value) = self.cached_status(name, stamp) {
            return value;
        }
        let Ok(Some((stamp, value))) = read_file_json::<ProjectStatus>(&path) else {
            return ProjectStatus::default();
        };
        let value = Arc::new(value);
        self.memory_write().statuses.insert(
            name.clone(),
            Entry {
                fingerprint: stamp,
                value: Arc::clone(&value),
            },
        );
        self.note_write();
        (*value).clone()
    }

    pub fn write_status(&self, name: &Name, status: &ProjectStatus) -> Result<(), String> {
        let path = self.status_path(name);
        write_json(&path, status)?;
        let stamp = fingerprint(&path);
        self.memory_write().statuses.insert(
            name.clone(),
            Entry {
                fingerprint: stamp,
                value: Arc::new(status.clone()),
            },
        );
        self.note_write();
        Ok(())
    }

    pub fn apps(&self, name: &Name) -> Result<Option<CachedApps>, String> {
        let Some(cached) = self.read_shared(name)? else {
            return Ok(None);
        };
        let apps = platform_domain::parse(&cached.apps_yaml)
            .map_err(|error| format!("{name}: {error}"))?;
        Ok(Some(CachedApps {
            apps,
            commit: cached.commit.clone(),
        }))
    }

    pub fn names(&self, name: &Name) -> Vec<Name> {
        match self.apps(name) {
            Ok(Some(cached)) => cached.apps.into_iter().map(|app| app.name).collect(),
            _ => Vec::new(),
        }
    }

    pub fn keys(&self, names: &[Name]) -> Vec<ProjectKey> {
        names
            .iter()
            .map(|name| {
                (
                    name.clone(),
                    fingerprint(&self.cache_path(name)),
                    fingerprint(&self.status_path(name)),
                )
            })
            .collect()
    }

    pub fn published_images(&self) -> BTreeSet<String> {
        let mut images = BTreeSet::new();
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return images;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) else {
                continue;
            };
            let is_json = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            if !is_json || name.ends_with(".status.json") {
                continue;
            }
            if let Ok(Some((_, cached))) = read_file_json::<CachedProject>(&path) {
                images.extend(cached.pinned_images.into_values());
            }
        }
        images
    }

    pub fn remove(&self, name: &Name) -> Result<(), String> {
        for path in [self.cache_path(name), self.status_path(name)] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => return Err(format!("{}: {source}", path.display())),
            }
        }
        let mut memory = self.memory_write();
        memory.projects.remove(name);
        memory.statuses.remove(name);
        self.note_write();
        Ok(())
    }

    fn cached_project(&self, name: &Name, stamp: Fingerprint) -> Option<Arc<CachedProject>> {
        let memory = self.memory_read();
        memory
            .projects
            .get(name)
            .filter(|entry| entry.fingerprint == stamp)
            .map(|entry| Arc::clone(&entry.value))
    }

    fn cached_status(&self, name: &Name, stamp: Fingerprint) -> Option<ProjectStatus> {
        let memory = self.memory_read();
        memory
            .statuses
            .get(name)
            .filter(|entry| entry.fingerprint == stamp)
            .map(|entry| (*entry.value).clone())
    }

    fn evict_project(&self, name: &Name) {
        if self.memory_write().projects.remove(name).is_some() {
            self.note_write();
        }
    }

    fn memory_read(&self) -> std::sync::RwLockReadGuard<'_, Memory> {
        self.memory
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn memory_write(&self) -> std::sync::RwLockWriteGuard<'_, Memory> {
        self.memory
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn cache_path(&self, name: &Name) -> PathBuf {
        self.root.join(format!("{name}.json"))
    }

    fn status_path(&self, name: &Name) -> PathBuf {
        self.root.join(format!("{name}.status.json"))
    }
}

fn read_file_json<T: serde::de::DeserializeOwned>(
    path: &Path,
) -> Result<Option<(Fingerprint, T)>, String> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(format!("{}: {source}", path.display())),
    };
    let metadata = file
        .metadata()
        .map_err(|source| format!("{}: {source}", path.display()))?;
    let stamp = fingerprint_of(&metadata);
    let mut raw = String::new();
    file.read_to_string(&mut raw)
        .map_err(|source| format!("{}: {source}", path.display()))?;
    let value =
        serde_json::from_str(&raw).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some((stamp, value)))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let raw =
        serde_json::to_vec_pretty(value).map_err(|error| format!("{}: {error}", path.display()))?;
    crate::runtime::atomic::write_atomic_derived(path, &raw)
        .map_err(|error| format!("{}: {error}", path.display()))
}

pub(super) fn fingerprint(path: &Path) -> Fingerprint {
    std::fs::metadata(path).map_or((0, 0), |metadata| fingerprint_of(&metadata))
}

fn fingerprint_of(metadata: &std::fs::Metadata) -> Fingerprint {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|age| u64::try_from(age.as_nanos()).ok())
        .unwrap_or(0);
    (modified, metadata.len())
}
