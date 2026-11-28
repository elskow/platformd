use super::state::{State, StateError};
use std::path::Path;
use std::sync::Mutex;

/// One lock for the whole `state.json` lifecycle. It lives here, next to the
/// only type that loads and stores it, so no feature module has to own the
/// coordination primitive.
static STATE_LOCK: Mutex<()> = Mutex::new(());

pub fn lock_state() -> std::sync::MutexGuard<'static, ()> {
    STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct StateStore {
    _private: (),
}

impl StateStore {
    pub const fn new() -> Self {
        StateStore { _private: () }
    }

    pub fn update<T>(
        &self,
        path: &Path,
        f: impl FnOnce(&mut State) -> Result<T, StateError>,
    ) -> Result<T, StateError> {
        let _guard = lock_state();
        let mut state = State::load(path)?;
        let out = f(&mut state)?;
        state.store(path)?;
        Ok(out)
    }

    pub fn read<T>(&self, path: &Path, f: impl FnOnce(&State) -> T) -> Result<T, StateError> {
        let _guard = lock_state();
        let state = State::load(path)?;
        Ok(f(&state))
    }
}

impl Default for StateStore {
    fn default() -> Self {
        StateStore::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workloads::{lifecycle::Lifecycle, state::WorkloadState};

    fn path(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("platform-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("state.json")
    }

    fn workload(lifecycle: Lifecycle) -> WorkloadState {
        WorkloadState {
            kind: platform_core::Kind::Web,
            deployment: None,
            lifecycle,
            port: 8101,
            missing_env_file: None,
            since: 1,
        }
    }

    #[test]
    fn concurrent_updates_do_not_lose_writes() {
        use std::sync::Arc;
        let store = Arc::new(StateStore::new());
        let p = Arc::new(path("concurrent"));
        let mut handles = Vec::new();
        for index in 0..8 {
            let store = store.clone();
            let p = p.clone();
            handles.push(std::thread::spawn(move || {
                store
                    .update(&p, |state| {
                        state
                            .workloads
                            .insert(format!("app-{index}"), workload(Lifecycle::Asleep));
                        Ok(())
                    })
                    .unwrap();
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let count = store.read(&p, |state| state.workloads.len()).unwrap();
        assert_eq!(count, 8, "every concurrent insert must survive");
    }

    #[test]
    fn a_failed_update_leaves_the_file_alone() {
        let store = StateStore::new();
        let p = path("rollback");
        store
            .update(&p, |state| {
                state
                    .workloads
                    .insert("go-hello".into(), workload(Lifecycle::Running));
                Ok(())
            })
            .unwrap();
        let _: Result<(), StateError> = store.update(&p, |state| {
            state.workloads.clear();
            Err(StateError::Io {
                path: p.clone(),
                source: std::io::Error::other("nope"),
            })
        });
        let count = store.read(&p, |state| state.workloads.len()).unwrap();
        assert_eq!(
            count, 1,
            "a failed update must not persist its partial work"
        );
    }
}
