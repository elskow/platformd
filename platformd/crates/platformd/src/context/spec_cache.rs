use super::Api;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Default)]
pub(super) struct SpecCache {
    inner: Mutex<Option<Entry>>,
}

#[derive(Debug)]
struct Entry {
    path: PathBuf,
    mtime_ns: u64,
    len: u64,
    body: Arc<str>,
}

#[derive(Serialize)]
struct SpecView<'a> {
    path: String,
    yaml: &'a str,
}

impl Api {
    pub(crate) fn spec_json(&self) -> Result<Arc<str>, String> {
        let spec = self.spec_file();
        let path = spec.path();
        let metadata =
            std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let key = spec_key(&metadata);
        if let Some((mtime_ns, len)) = key {
            let guard = self
                .spec_cache
                .inner
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = guard.as_ref() {
                if entry.path.as_path() == path && entry.mtime_ns == mtime_ns && entry.len == len {
                    return Ok(Arc::clone(&entry.body));
                }
            }
        }
        let yaml = spec.read().map_err(|error| error.to_string())?;
        let path_display = path.display().to_string();
        let body: Arc<str> = Arc::from(
            serde_json::to_string(&SpecView {
                path: path_display,
                yaml: &yaml,
            })
            .map_err(|error| error.to_string())?,
        );
        if let Some((mtime_ns, len)) = key {
            let mut guard = self
                .spec_cache
                .inner
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = Some(Entry {
                path: path.to_path_buf(),
                mtime_ns,
                len,
                body: Arc::clone(&body),
            });
        }
        Ok(body)
    }

    pub(crate) fn clear_spec_cache(&self) {
        let mut guard = self
            .spec_cache
            .inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = None;
    }
}

fn spec_key(metadata: &std::fs::Metadata) -> Option<(u64, u64)> {
    let modified = metadata.modified().ok()?;
    let elapsed = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    let nanos = u64::try_from(elapsed.as_nanos()).ok()?;
    Some((nanos, metadata.len()))
}
