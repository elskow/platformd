use super::state::{State, StateError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The desired/observed state, held in memory and written through to one file.
///
/// The daemon is the only writer: `cache` is the mutual exclusion for it, so the
/// copy is authoritative between calls. Before this, every dashboard poll re-read
/// and re-parsed the file, and every mutation was a full load-modify-store.
///
/// Consequence worth knowing: an external edit of the state file while the daemon
/// runs is not observed. That was already unsupported — one writer by design — but
/// it is now silent rather than merely discouraged.
#[derive(Debug)]
pub struct StateStore {
    cache: Mutex<Option<(PathBuf, State)>>,
}

impl StateStore {
    pub const fn new() -> Self {
        StateStore {
            cache: Mutex::new(None),
        }
    }

    /// Take the cache lock, loading `path` first when the cache holds another one.
    fn borrow(
        &self,
        path: &Path,
    ) -> Result<std::sync::MutexGuard<'_, Option<(PathBuf, State)>>, StateError> {
        let mut guard = self.cache.lock().expect("state cache poisoned");
        let stale = !matches!(guard.as_ref(), Some((cached, _)) if cached == path);
        if stale {
            match State::load(path) {
                Ok(loaded) => *guard = Some((path.to_path_buf(), loaded)),
                // Never leave a previous path's copy to answer for a broken one.
                Err(e) => {
                    *guard = None;
                    return Err(e);
                }
            }
        }
        Ok(guard)
    }

    pub fn update<T, E>(
        &self,
        path: &Path,
        f: impl FnOnce(&mut State) -> Result<T, E>,
    ) -> Result<T, E>
    where
        E: From<StateError>,
    {
        let mut guard = self.borrow(path)?;
        let (_, cached) = guard.as_mut().expect("borrow just populated the cache");
        // Apply to a copy and commit only on success: a closure that fails after
        // mutating must leave both the file and the cache as they were.
        let mut next = cached.clone();
        let out = f(&mut next)?;
        next.store(path)?;
        *cached = next;
        Ok(out)
    }

    pub fn load(&self, path: &Path) -> Result<State, StateError> {
        let guard = self.borrow(path)?;
        Ok(guard
            .as_ref()
            .expect("borrow just populated the cache")
            .1
            .clone())
    }

    pub fn read<T>(&self, path: &Path, f: impl FnOnce(&State) -> T) -> Result<T, StateError> {
        let guard = self.borrow(path)?;
        Ok(f(&guard
            .as_ref()
            .expect("borrow just populated the cache")
            .1))
    }
}

impl Default for StateStore {
    fn default() -> Self {
        StateStore::new()
    }
}
