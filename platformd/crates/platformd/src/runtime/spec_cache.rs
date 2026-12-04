use platform_domain::App;
use std::path::Path;
use std::sync::{Arc, Mutex};

type Cache = Mutex<Option<(SpecKey, Result<Arc<[App]>, String>)>>;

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

fn empty_spec() -> Arc<[App]> {
    Arc::from(Vec::new())
}

#[derive(Debug, Default)]
pub struct SpecCache {
    cache: Cache,
}

impl SpecCache {
    pub fn get(&self, yaml: &Path) -> Result<Arc<[App]>, String> {
        let Ok(meta) = std::fs::metadata(yaml) else {
            return Ok(empty_spec());
        };
        let Some(key) = SpecKey::of(&meta) else {
            return Ok(empty_spec());
        };
        if let Ok(cache) = self.cache.lock() {
            if let Some((cached, outcome)) = cache.as_ref() {
                if *cached == key {
                    return outcome.clone();
                }
            }
        }
        let outcome = match std::fs::read_to_string(yaml) {
            Ok(raw) if raw.trim().is_empty() => Ok(empty_spec()),
            Ok(raw) => platform_domain::parse(&raw)
                .map(Arc::from)
                .map_err(|e| format!("apps.yaml does not parse: {e}")),
            Err(_) => Ok(empty_spec()),
        };
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some((key, outcome.clone()));
        }
        outcome
    }
}
