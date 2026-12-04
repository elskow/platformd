use super::state::{State, StateError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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

    fn borrow(
        &self,
        path: &Path,
    ) -> Result<std::sync::MutexGuard<'_, Option<(PathBuf, State)>>, StateError> {
        let mut guard = self.cache.lock().expect("state cache poisoned");
        let stale = !matches!(guard.as_ref(), Some((cached, _)) if cached == path);
        if stale {
            match State::load(path) {
                Ok(loaded) => *guard = Some((path.to_path_buf(), loaded)),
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
