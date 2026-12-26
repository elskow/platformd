use super::state::{State, StateError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

#[derive(Debug)]
pub struct StateStore {
    write_lock: Mutex<()>,
    cache: RwLock<Option<(PathBuf, State)>>,
}

impl StateStore {
    pub const fn new() -> Self {
        StateStore {
            write_lock: Mutex::new(()),
            cache: RwLock::new(None),
        }
    }

    fn ensure_loaded(&self, path: &Path) -> Result<(), StateError> {
        {
            let guard = self.cache.read().expect("state cache poisoned");
            if matches!(guard.as_ref(), Some((cached, _)) if cached == path) {
                return Ok(());
            }
        }
        let mut guard = self.cache.write().expect("state cache poisoned");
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
        Ok(())
    }

    pub fn update<T, E>(
        &self,
        path: &Path,
        f: impl FnOnce(&mut State) -> Result<T, E>,
    ) -> Result<T, E>
    where
        E: From<StateError>,
    {
        let _write = self.write_lock.lock().expect("state write lock poisoned");
        let prev = self.load(path)?;
        let mut next = prev.clone();
        let out = f(&mut next)?;
        if next != prev || !path.exists() {
            next.store(path)?;
        }
        let mut guard = self.cache.write().expect("state cache poisoned");
        *guard = Some((path.to_path_buf(), next));
        Ok(out)
    }

    pub fn load(&self, path: &Path) -> Result<State, StateError> {
        self.read(path, Clone::clone)
    }

    pub fn read<T>(&self, path: &Path, f: impl FnOnce(&State) -> T) -> Result<T, StateError> {
        self.ensure_loaded(path)?;
        let guard = self.cache.read().expect("state cache poisoned");
        if let Some((cached, state)) = guard.as_ref() {
            if cached == path {
                return Ok(f(state));
            }
        }
        drop(guard);
        let loaded = State::load(path)?;
        let out = f(&loaded);
        let mut write = self.cache.write().expect("state cache poisoned");
        *write = Some((path.to_path_buf(), loaded));
        Ok(out)
    }
}

impl Default for StateStore {
    fn default() -> Self {
        StateStore::new()
    }
}
