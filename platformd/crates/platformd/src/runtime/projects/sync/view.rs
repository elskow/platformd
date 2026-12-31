use super::Projects;
use crate::runtime::projects::{BuildRecord, CachedProject, ProjectStatus};
use platform_domain::Name;
use std::sync::Arc;
use std::time::{Duration, Instant};

const VIEW_TTL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone)]
pub(crate) struct ProjectView {
    pub(crate) status: ProjectStatus,
    pub(crate) cached: Option<Arc<CachedProject>>,
    pub(crate) build: BuildRecord,
}

#[derive(Debug)]
pub(super) struct ViewEntry {
    revisions: (u64, u64),
    checked: Instant,
    view: ProjectView,
}

impl Projects {
    pub(crate) fn view_snapshot(&self, name: &Name) -> ProjectView {
        let revisions = self.state_revision();
        if let Ok(cache) = self.view_cache.lock() {
            if let Some(entry) = cache.get(name) {
                if entry.revisions == revisions && entry.checked.elapsed() < VIEW_TTL {
                    return entry.view.clone();
                }
            }
        }
        let view = ProjectView {
            status: self.status(name),
            cached: self.cached(name),
            build: self.build(name),
        };
        if let Ok(mut cache) = self.view_cache.lock() {
            cache.insert(
                name.clone(),
                ViewEntry {
                    revisions,
                    checked: Instant::now(),
                    view: view.clone(),
                },
            );
        }
        view
    }
}
