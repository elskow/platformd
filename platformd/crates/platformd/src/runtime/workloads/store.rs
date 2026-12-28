use super::state::{State, StateError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

#[derive(Debug)]
pub struct StateStore {
    write_lock: Mutex<()>,
    cache: RwLock<Option<(PathBuf, Arc<State>)>>,
}

impl StateStore {
    pub const fn new() -> Self {
        StateStore {
            write_lock: Mutex::new(()),
            cache: RwLock::new(None),
        }
    }

    fn cached(&self, path: &Path) -> Option<Arc<State>> {
        let guard = self.cache.read().expect("state cache poisoned");
        guard
            .as_ref()
            .filter(|(cached, _)| cached == path)
            .map(|(_, state)| Arc::clone(state))
    }

    fn load_arc(&self, path: &Path) -> Result<Arc<State>, StateError> {
        if let Some(state) = self.cached(path) {
            return Ok(state);
        }
        let loaded = Arc::new(State::load(path)?);
        let mut guard = self.cache.write().expect("state cache poisoned");
        if let Some((cached, state)) = guard.as_ref() {
            if cached == path {
                return Ok(Arc::clone(state));
            }
        }
        *guard = Some((path.to_path_buf(), Arc::clone(&loaded)));
        Ok(loaded)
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
        let prev = self.load_arc(path)?;
        let mut next = (*prev).clone();
        let out = f(&mut next)?;
        if next != *prev || !path.exists() {
            next.store(path)?;
            let mut guard = self.cache.write().expect("state cache poisoned");
            *guard = Some((path.to_path_buf(), Arc::new(next)));
        }
        Ok(out)
    }

    pub fn load(&self, path: &Path) -> Result<State, StateError> {
        self.read(path, Clone::clone)
    }

    pub fn load_shared(&self, path: &Path) -> Result<Arc<State>, StateError> {
        self.load_arc(path)
    }

    pub fn read<T>(&self, path: &Path, f: impl FnOnce(&State) -> T) -> Result<T, StateError> {
        let state = self.load_arc(path)?;
        Ok(f(&state))
    }
}

impl Default for StateStore {
    fn default() -> Self {
        StateStore::new()
    }
}
