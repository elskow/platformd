use crate::runtime::projects::{merge, Fleet, FleetStateKey, Projects};
use crate::runtime::spec_file::SpecFile;
use platform_domain::{FleetSpec, Limits, Name, QuotaDefaults};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FLEET_EXTERNAL_CHECK_TTL: Duration = Duration::from_secs(1);

#[derive(Debug)]
struct CachedFleet {
    key: FleetKey,
    names: Vec<Name>,
    outcome: Result<Arc<Fleet>, String>,
    revisions: (u64, u64),
    validated_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FleetKey {
    spec: SpecKey,
    state: FleetStateKey,
    limits: Limits,
    quota: QuotaDefaults,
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
    cache: Mutex<Option<CachedFleet>>,
}

impl FleetCache {
    pub fn get(
        &self,
        spec: &SpecFile,
        projects: &Projects,
        limits: Limits,
        quota: QuotaDefaults,
    ) -> Result<Arc<Fleet>, String> {
        use std::io::Read as _;
        let meta = match std::fs::metadata(spec.path()) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return empty_fleet(limits, quota);
            }
            Err(e) => return Err(format!("{}: {e}", spec.path().display())),
        };
        let Some(spec_key) = SpecKey::of(&meta) else {
            return empty_fleet(limits, quota);
        };
        if let Ok(mut cache) = self.cache.lock() {
            if let Some(cached) = cache.as_mut() {
                if cached.key.spec == spec_key
                    && cached.key.limits == limits
                    && cached.key.quota == quota
                {
                    let revision = projects.state_revision();
                    if cached.revisions == revision
                        && cached.validated_at.elapsed() < FLEET_EXTERNAL_CHECK_TTL
                    {
                        return cached.outcome.clone();
                    }
                    if projects.fleet_keys(&cached.names) == cached.key.state {
                        cached.revisions = projects.state_revision();
                        cached.validated_at = Instant::now();
                        return cached.outcome.clone();
                    }
                }
            }
        }
        let mut file = match std::fs::File::open(spec.path()) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return empty_fleet(limits, quota);
            }
            Err(e) => return Err(format!("{}: {e}", spec.path().display())),
        };
        let file_key = file
            .metadata()
            .ok()
            .and_then(|m| SpecKey::of(&m))
            .unwrap_or(spec_key);
        let mut raw = String::new();
        file.read_to_string(&mut raw)
            .map_err(|e| format!("{}: {e}", spec.path().display()))?;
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
        let revisions = projects.state_revision();
        let key = FleetKey {
            spec: file_key,
            state: projects.fleet_keys(&names),
            limits,
            quota,
        };
        let outcome = match parsed {
            Err(message) => Err(message),
            Ok(spec) => projects
                .merge(spec, limits, quota)
                .map(Arc::new)
                .map_err(|error| error.to_string()),
        };
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some(CachedFleet {
                key,
                names,
                outcome: outcome.clone(),
                revisions,
                validated_at: Instant::now(),
            });
        }
        outcome
    }
}
