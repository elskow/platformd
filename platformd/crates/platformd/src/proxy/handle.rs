use super::upstream::UpstreamPool;
use super::wake::Wake;
use platform_domain::{App, Name};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub name: Name,
    pub listen_port: u16,
    pub target_port: u16,
}

#[derive(Debug)]
pub(super) struct RouteRuntime {
    pub(super) route: Route,
    last_active: AtomicU64,
    inflight: AtomicUsize,
    freezing: AtomicBool,
    ready_revision: AtomicU64,
    ready_state: AtomicU8,
    freeze_notify: tokio::sync::Notify,
    upstream: UpstreamPool,
}

impl RouteRuntime {
    fn new(route: Route) -> Self {
        RouteRuntime {
            upstream: UpstreamPool::new(route.target_port),
            route,
            last_active: AtomicU64::new(0),
            inflight: AtomicUsize::new(0),
            freezing: AtomicBool::new(false),
            ready_revision: AtomicU64::new(u64::MAX),
            ready_state: AtomicU8::new(0),
            freeze_notify: tokio::sync::Notify::new(),
        }
    }

    pub(super) fn begin_request(self: &Arc<Self>, now: u64) -> RequestGuard {
        self.inflight.fetch_add(1, Ordering::SeqCst);
        if self.last_active.load(Ordering::Relaxed) < now {
            self.last_active.store(now, Ordering::Relaxed);
        }
        RequestGuard {
            runtime: Arc::clone(self),
        }
    }

    pub(super) fn is_freezing(&self) -> bool {
        self.freezing.load(Ordering::SeqCst)
    }

    pub(super) async fn wait_until_not_freezing(&self) {
        loop {
            let notified = self.freeze_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if !self.is_freezing() {
                return;
            }
            notified.await;
        }
    }

    pub(super) fn cached_wake(&self, revision: u64) -> Option<Wake> {
        if self.ready_revision.load(Ordering::Acquire) != revision {
            return None;
        }
        match self.ready_state.load(Ordering::Relaxed) {
            1 => Some(Wake::Ready),
            2 => Some(Wake::Starting),
            3 => Some(Wake::Unavailable),
            _ => None,
        }
    }

    pub(super) fn cache_wake(&self, revision: u64, wake: Wake) {
        let state = match wake {
            Wake::Ready => 1,
            Wake::Starting => 2,
            Wake::Unavailable => 3,
        };
        self.ready_state.store(state, Ordering::Relaxed);
        self.ready_revision.store(revision, Ordering::Release);
    }

    fn try_begin_freezing(&self) -> bool {
        if self.inflight.load(Ordering::SeqCst) > 0 {
            return false;
        }
        if self
            .freezing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        self.upstream.invalidate();
        true
    }

    fn end_freezing(&self) {
        if self.freezing.swap(false, Ordering::SeqCst) {
            self.freeze_notify.notify_waiters();
        }
    }

    fn clear_freezing(&self) {
        if self.freezing.swap(false, Ordering::SeqCst) {
            self.freeze_notify.notify_waiters();
        }
    }

    pub(super) fn upstream_authority(&self) -> &hyper::http::uri::Authority {
        self.upstream.authority()
    }

    pub(super) fn upstream_client(&self) -> super::upstream::UpstreamClient {
        self.upstream.client()
    }
}

#[derive(Debug)]
struct Inner {
    routes: RwLock<Vec<Arc<RouteRuntime>>>,
    registry: Mutex<BTreeMap<String, Arc<RouteRuntime>>>,
    retiring: Mutex<Vec<Arc<RouteRuntime>>>,
    apps: RwLock<Option<Arc<[App]>>>,
    wake_lock: Mutex<()>,
    notify: tokio::sync::Notify,
}

#[derive(Debug, Clone)]
pub struct Proxy {
    inner: Arc<Inner>,
}

impl Default for Proxy {
    fn default() -> Self {
        Proxy::new()
    }
}

impl Proxy {
    pub fn new() -> Self {
        Proxy {
            inner: Arc::new(Inner {
                routes: RwLock::new(Vec::new()),
                registry: Mutex::new(BTreeMap::new()),
                retiring: Mutex::new(Vec::new()),
                apps: RwLock::new(None),
                wake_lock: Mutex::new(()),
                notify: tokio::sync::Notify::new(),
            }),
        }
    }

    pub fn set_routes(&self, mut routes: Vec<Route>) {
        routes.sort_by_key(|route| route.listen_port);
        routes.dedup_by_key(|route| route.listen_port);
        {
            let guard = self
                .inner
                .routes
                .read()
                .unwrap_or_else(PoisonError::into_inner);
            if guard.len() == routes.len()
                && guard
                    .iter()
                    .zip(&routes)
                    .all(|(runtime, route)| runtime.route == *route)
            {
                return;
            }
        }

        let mut registry = self
            .inner
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut runtimes = Vec::with_capacity(routes.len());
        for route in routes {
            let runtime = match registry.get(route.name.as_str()) {
                Some(existing) if existing.route == route => Arc::clone(existing),
                _ => Arc::new(RouteRuntime::new(route)),
            };
            runtimes.push(runtime);
        }

        let mut next_registry = BTreeMap::new();
        for runtime in &runtimes {
            next_registry.insert(runtime.route.name.to_string(), Arc::clone(runtime));
        }
        let previous = std::mem::replace(&mut *registry, next_registry);

        let mut retiring = self
            .inner
            .retiring
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for (name, runtime) in previous {
            let still_live = registry
                .get(name.as_str())
                .is_some_and(|current| Arc::ptr_eq(current, &runtime));
            if !still_live && runtime.inflight.load(Ordering::SeqCst) > 0 {
                retiring.push(runtime);
            }
        }
        retiring.retain(|runtime| runtime.inflight.load(Ordering::SeqCst) > 0);
        drop(retiring);
        drop(registry);

        {
            let mut guard = self
                .inner
                .routes
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = runtimes;
        }
        self.inner.notify.notify_one();
    }

    pub fn routes(&self) -> Vec<Route> {
        self.inner
            .routes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|runtime| runtime.route.clone())
            .collect()
    }

    pub(super) fn route_runtimes(&self) -> Vec<Arc<RouteRuntime>> {
        self.inner
            .routes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_apps(&self, apps: Vec<App>) {
        let mut guard = self
            .inner
            .apps
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(Arc::from(apps));
    }

    pub(super) fn apps(&self) -> Option<Arc<[App]>> {
        self.inner
            .apps
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub async fn changed(&self) {
        self.inner.notify.notified().await;
    }

    fn runtime_for(&self, name: &str) -> Option<Arc<RouteRuntime>> {
        self.inner
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned()
    }

    fn runtime_or_synthetic(&self, name: &Name) -> Arc<RouteRuntime> {
        let mut registry = self
            .inner
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(runtime) = registry.get(name.as_str()) {
            return Arc::clone(runtime);
        }
        let runtime = Arc::new(RouteRuntime::new(Route {
            name: name.clone(),
            listen_port: 0,
            target_port: 0,
        }));
        registry.insert(name.to_string(), Arc::clone(&runtime));
        runtime
    }

    pub fn begin_request(&self, name: &Name, now: u64) -> RequestGuard {
        let runtime = self.runtime_or_synthetic(name);
        runtime.begin_request(now)
    }

    pub fn activity(&self) -> Vec<(String, u64, bool)> {
        let mut rows: BTreeMap<String, (u64, bool)> = BTreeMap::new();
        {
            let registry = self
                .inner
                .registry
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for runtime in registry.values() {
                let busy = runtime.inflight.load(Ordering::SeqCst) > 0;
                let last_active = runtime.last_active.load(Ordering::Relaxed);
                let entry = rows
                    .entry(runtime.route.name.to_string())
                    .or_insert((0, false));
                entry.0 = entry.0.max(last_active);
                entry.1 |= busy;
            }
        }
        {
            let mut retiring = self
                .inner
                .retiring
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            retiring.retain(|runtime| runtime.inflight.load(Ordering::SeqCst) > 0);
            for runtime in retiring.iter() {
                let busy = runtime.inflight.load(Ordering::SeqCst) > 0;
                let last_active = runtime.last_active.load(Ordering::Relaxed);
                let entry = rows
                    .entry(runtime.route.name.to_string())
                    .or_insert((0, false));
                entry.0 = entry.0.max(last_active);
                entry.1 |= busy;
            }
        }
        rows.into_iter()
            .map(|(name, (last_active, busy))| (name, last_active, busy))
            .collect()
    }

    pub fn try_begin_freezing(&self, name: &str) -> bool {
        let Ok(parsed) = Name::new(name) else {
            return false;
        };
        let runtime = self.runtime_or_synthetic(&parsed);
        let retiring_busy = self
            .inner
            .retiring
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|runtime| {
                runtime.route.name.as_str() == name && runtime.inflight.load(Ordering::SeqCst) > 0
            });
        !retiring_busy && runtime.try_begin_freezing()
    }

    pub fn end_freezing(&self, name: &str) {
        if let Some(runtime) = self.runtime_for(name) {
            runtime.end_freezing();
        }
    }

    pub fn clear_freezing(&self) {
        {
            let registry = self
                .inner
                .registry
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for runtime in registry.values() {
                runtime.clear_freezing();
            }
        }
        let retiring = self
            .inner
            .retiring
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for runtime in retiring.iter() {
            runtime.clear_freezing();
        }
    }

    pub fn is_freezing(&self, name: &str) -> bool {
        self.runtime_for(name)
            .is_some_and(|runtime| runtime.is_freezing())
    }

    pub(super) fn lock_wake(&self) -> MutexGuard<'_, ()> {
        self.inner
            .wake_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug)]
pub struct RequestGuard {
    runtime: Arc<RouteRuntime>,
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        self.runtime.inflight.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn routes_for(
    desired: &platform_domain::DesiredState,
    ports: &crate::runtime::Ports,
) -> Vec<Route> {
    desired
        .deployed()
        .filter(|app| app.kind == platform_domain::Kind::Web)
        .filter_map(|app| {
            ports.recorded(&app.name).map(|slot| Route {
                name: app.name.clone(),
                listen_port: slot.get(),
                target_port: slot.container(),
            })
        })
        .collect()
}
