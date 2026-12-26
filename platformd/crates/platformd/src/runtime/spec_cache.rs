use crate::runtime::projects::{merge, Fleet, Projects};
use crate::runtime::spec_file::SpecFile;
use platform_domain::{FleetSpec, Limits, Name, QuotaDefaults};
use std::sync::{Arc, Mutex};

type Cache = Mutex<Option<(FleetKey, Vec<Name>, Result<Arc<Fleet>, String>)>>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct FleetKey {
    spec: SpecKey,
    projects: Vec<(String, (u64, u64))>,
}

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

fn empty_spec() -> FleetSpec {
    FleetSpec {
        apps: Vec::new(),
        projects: Vec::new(),
        routes: Vec::new(),
    }
}

fn empty_fleet(limits: Limits, quota: QuotaDefaults) -> Result<Arc<Fleet>, String> {
    merge::local_only(empty_spec(), limits, quota)
        .map(Arc::new)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Default)]
pub struct FleetCache {
    cache: Cache,
}

impl FleetCache {
    pub fn get(
        &self,
        spec: &SpecFile,
        projects: &Projects,
        limits: Limits,
        quota: QuotaDefaults,
    ) -> Result<Arc<Fleet>, String> {
        let Ok(meta) = std::fs::metadata(spec.path()) else {
            return empty_fleet(limits, quota);
        };
        let Some(spec_key) = SpecKey::of(&meta) else {
            return empty_fleet(limits, quota);
        };
        if let Ok(cache) = self.cache.lock() {
            if let Some((cached, project_names, outcome)) = cache.as_ref() {
                if cached.spec == spec_key && cached.projects == projects.keys(project_names) {
                    return outcome.clone();
                }
            }
        }
        let Ok(raw) = std::fs::read_to_string(spec.path()) else {
            return empty_fleet(limits, quota);
        };
        let parsed = if raw.trim().is_empty() {
            Ok(empty_spec())
        } else {
            platform_domain::parse_fleet(&raw)
                .map_err(|error| format!("apps.yaml does not parse: {error}"))
        };
        let names: Vec<Name> = parsed.as_ref().map_or_default(|spec| {
            spec.projects
                .iter()
                .map(|project| project.name.clone())
                .collect()
        });
        let key = FleetKey {
            spec: spec_key,
            projects: projects.keys(&names),
        };
        let outcome = match parsed {
            Err(message) => Err(message),
            Ok(spec) => projects
                .merge(spec, limits, quota)
                .map(Arc::new)
                .map_err(|error| error.to_string()),
        };
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some((key, names, outcome.clone()));
        }
        outcome
    }
}
