use super::Api;
use crate::runtime::metrics::{Load, Memory, Nginx, Uptime};
use crate::runtime::projects::Fleet;
use crate::runtime::workloads::State;
use crate::views::HistorySummary;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const DASHBOARD_CACHE_TTL: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub(crate) struct DashboardKey {
    pub(crate) state: Arc<State>,
    pub(crate) history: Arc<HistorySummary>,
    pub(crate) fleet: Option<Arc<Fleet>>,
    pub(crate) unmanaged: Option<Arc<[String]>>,
    pub(crate) memory: Memory,
    pub(crate) load: Load,
    pub(crate) uptime: Uptime,
    pub(crate) nginx: Option<Nginx>,
    pub(crate) projects_revision: (u64, u64),
}

#[derive(Debug)]
struct Entry {
    at: Instant,
    key: DashboardKey,
    body: Arc<str>,
}

#[derive(Debug, Default)]
pub(super) struct DashboardCache {
    inner: Mutex<Option<Entry>>,
}

impl Api {
    pub(crate) fn cached_dashboard(&self, key: &DashboardKey) -> Option<Arc<str>> {
        let guard = self
            .dashboard_cache
            .inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = guard.as_ref()?;
        if entry.at.elapsed() >= DASHBOARD_CACHE_TTL || !same_key(&entry.key, key) {
            return None;
        }
        Some(Arc::clone(&entry.body))
    }

    pub(crate) fn store_dashboard(&self, key: DashboardKey, body: Arc<str>) {
        let mut guard = self
            .dashboard_cache
            .inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(Entry {
            at: Instant::now(),
            key,
            body,
        });
    }
}

fn same_key(left: &DashboardKey, right: &DashboardKey) -> bool {
    Arc::ptr_eq(&left.state, &right.state)
        && Arc::ptr_eq(&left.history, &right.history)
        && same_arc(left.fleet.as_ref(), right.fleet.as_ref())
        && same_arc(left.unmanaged.as_ref(), right.unmanaged.as_ref())
        && left.memory == right.memory
        && left.load == right.load
        && left.uptime == right.uptime
        && left.nginx == right.nginx
        && left.projects_revision == right.projects_revision
}

fn same_arc<T: ?Sized>(left: Option<&Arc<T>>, right: Option<&Arc<T>>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => Arc::ptr_eq(left, right),
        (None, None) => true,
        _ => false,
    }
}
