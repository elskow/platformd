mod cache;
pub mod contract;
pub mod convert;
pub mod error;
pub mod github;
pub mod images;
pub mod merge;
mod nix;
pub mod ports;
mod sync;

pub use cache::{Cache, CachedApps, CachedProject, Fingerprint, ProjectKey, ProjectStatus};
pub use contract::{ContractApp, ProjectContract};
pub use convert::convert;
pub use error::ContractError;
pub use github::{Github, GithubError, GithubSettings, Installation, Repo};
pub use images::{pin, pin_contract, PinMode};
pub use merge::{Fleet, MergeError, Origin, Stale};
pub use nix::{Nix, NixError, ResolvedContract};
pub use ports::PortAllocator;
pub use sync::Projects;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectState {
    Pending,
    Ready,
    Stale,
    Error,
}

impl ProjectState {
    pub fn of(
        status: &ProjectStatus,
        cached: Option<&CachedProject>,
        stale: &[Stale],
        name: &platform_domain::Name,
    ) -> Self {
        if status.last_error.is_some() {
            ProjectState::Error
        } else if cached.is_none() {
            ProjectState::Pending
        } else if stale.iter().any(|entry| &entry.project == name) {
            ProjectState::Stale
        } else {
            ProjectState::Ready
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ProjectState::Pending => "pending",
            ProjectState::Ready => "ready",
            ProjectState::Stale => "stale",
            ProjectState::Error => "error",
        }
    }
}
