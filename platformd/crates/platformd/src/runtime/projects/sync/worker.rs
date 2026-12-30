use platform_domain::Name;
use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{PoisonError, Weak};
use std::time::Duration;

use super::Projects;

const MAX_DELIVERIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectChange {
    UiOnly,
    FleetChanged,
}


#[derive(Debug, Default)]
pub(super) struct DeliveryRing {
    order: VecDeque<String>,
    seen: BTreeSet<String>,
}

impl DeliveryRing {
    pub(super) fn accept(&mut self, id: &str) -> bool {
        if id.is_empty() {
            return true;
        }
        if self.seen.contains(id) {
            return false;
        }
        if self.order.len() >= MAX_DELIVERIES {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        self.order.push_back(id.to_string());
        self.seen.insert(id.to_string());
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Job {
    Project(Name),
    NixGc,
}

struct WorkerGuard(Weak<Projects>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if let Some(projects) = self.0.upgrade() {
            *projects
                .active
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
            projects.worker_running.store(false, Ordering::Release);
        }
    }
}

struct ActiveJobGuard<'a>(&'a Projects);

impl Drop for ActiveJobGuard<'_> {
    fn drop(&mut self) {
        *self
            .0
            .active
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the worker owns the weak handle so the thread can outlive the caller"
)]
pub(super) fn worker_loop(weak: Weak<Projects>) {
    let _guard = WorkerGuard(Weak::clone(&weak));
    loop {
        let Some(projects) = weak.upgrade() else {
            return;
        };
        if projects.shutdown.load(Ordering::Relaxed) {
            return;
        }
        let job = {
            let mut queue = projects.lock_queue();
            while queue.is_empty() {
                if projects.shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let waited = projects
                    .idle
                    .wait_timeout(queue, Duration::from_secs(1))
                    .unwrap_or_else(PoisonError::into_inner);
                queue = waited.0;
            }
            queue.pop_first()
        };
        if let Some(job) = job {
            *projects
                .active
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(job.clone());
            let _active = ActiveJobGuard(&projects);
            match job {
                Job::Project(name) => {
                    let _ = projects.sync(name.as_str());
                }
                Job::NixGc => {
                    projects.changed(super::ProjectChange::UiOnly);
                    let _ = projects.run_nix_gc(crate::unix_now());
                }
            }
        }
    }
}
