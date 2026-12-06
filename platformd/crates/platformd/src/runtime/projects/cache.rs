use platform_domain::{App, Name};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::contract::ProjectContract;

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
            app.image.clone_from(image);
        }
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

#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Cache { root }
    }

    pub fn read(&self, name: &Name) -> Result<Option<CachedProject>, String> {
        read_json(&self.cache_path(name))
    }

    pub fn write(&self, name: &Name, cached: &CachedProject) -> Result<(), String> {
        write_json(&self.cache_path(name), cached)
    }

    pub fn status(&self, name: &Name) -> ProjectStatus {
        read_json(&self.status_path(name))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn write_status(&self, name: &Name, status: &ProjectStatus) -> Result<(), String> {
        write_json(&self.status_path(name), status)
    }

    pub fn apps(&self, name: &Name) -> Result<Option<CachedApps>, String> {
        let Some(cached) = self.read(name)? else {
            return Ok(None);
        };
        let apps = platform_domain::parse(&cached.apps_yaml)
            .map_err(|error| format!("{name}: {error}"))?;
        Ok(Some(CachedApps {
            apps,
            commit: cached.commit,
        }))
    }

    pub fn names(&self, name: &Name) -> Vec<Name> {
        match self.apps(name) {
            Ok(Some(cached)) => cached.apps.into_iter().map(|app| app.name).collect(),
            _ => Vec::new(),
        }
    }

    pub fn keys(&self, names: &[Name]) -> Vec<(String, (u64, u64))> {
        let mut keys = Vec::with_capacity(names.len().saturating_mul(2));
        for name in names {
            for path in [self.cache_path(name), self.status_path(name)] {
                let stem = path
                    .file_stem()
                    .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
                keys.push((stem, fingerprint(&path)));
            }
        }
        keys
    }

    pub fn remove(&self, name: &Name) -> Result<(), String> {
        for path in [self.cache_path(name), self.status_path(name)] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => return Err(format!("{}: {source}", path.display())),
            }
        }
        Ok(())
    }

    fn cache_path(&self, name: &Name) -> PathBuf {
        self.root.join(format!("{name}.json"))
    }

    fn status_path(&self, name: &Name) -> PathBuf {
        self.root.join(format!("{name}.status.json"))
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(format!("{}: {source}", path.display())),
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Err(format!("{}: no parent directory", path.display()));
    };
    std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let raw =
        serde_json::to_vec_pretty(value).map_err(|error| format!("{}: {error}", path.display()))?;
    let tmp = temp_path(path);
    std::fs::write(&tmp, raw).map_err(|error| format!("{}: {error}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|error| format!("{}: {error}", path.display()))
}

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn temp_path(path: &Path) -> PathBuf {
    let name = path.file_name().map_or_else(
        || "project.json".into(),
        |name| name.to_string_lossy().into_owned(),
    );
    let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.tmp-{}-{serial}", std::process::id()))
}

fn fingerprint(path: &Path) -> (u64, u64) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return (0, 0);
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|age| u64::try_from(age.as_nanos()).ok())
        .unwrap_or(0);
    (modified, metadata.len())
}
