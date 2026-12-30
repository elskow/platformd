mod build;
mod builder;
mod cache;
pub mod contract;
pub mod convert;
pub mod error;
pub mod github;
pub mod images;
pub mod merge;
mod nix;
mod nix_build;
mod nix_gc;
pub mod ports;
mod sync;
pub(crate) mod webhook;

pub use build::{
    BuildEvent, BuildKey, BuildRecord, BuildState, BuildStore, BuildSubscription, LogSink,
};
pub use builder::{BuildFailure, Builder};
pub use cache::{Cache, CachedApps, CachedProject, Fingerprint, ProjectKey, ProjectStatus};
pub use contract::{BuildSpec, ContractApp, ProjectContract};
pub use convert::{convert, PreviewApp};
pub use error::ContractError;
pub use github::{Github, GithubError, GithubSettings, Installation, Repo};
pub use images::{pin, pin_contract, PinMode};
pub use merge::{Fleet, MergeError, Origin, Stale};
pub use nix::{Nix, NixError, ResolvedContract};
pub use nix_build::{expand_build_output, expand_build_output_for, host_system, BuiltArchive};
pub use nix_gc::{NixGcRecord, NixGcReport, NixGcStatus, NixGcView};
pub use ports::PortAllocator;
pub use sync::{ChangeHook, FleetStateKey, ProjectChange, Projects};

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
