//! The one owner of everything a workload is, does and looks like.
//!
//! A capability that cuts across reading, deciding and rendering used to live
//! in five modules (`state`, `store`, `reconcile`, `views`, `guidance`), which
//! is how the console badge and its count contradicted each other twice.
//! Everything here is pure except `state` (the file) and `control` (the node):
//!
//! - [`lifecycle`]: the lifecycle state machine and its transitions.
//! - [`health`]: what counts as up, healthy or idle. The badge in the console
//!   and the counts under it are computed here, never re-derived in views.
//! - [`state`]: the persisted shape plus load/store.
//! - [`store`]: the one writer, with the lock that serializes it.
//! - [`control`]: start, stop and heal, over `&dyn Activation`.

pub mod control;
pub mod health;
pub mod lifecycle;
pub mod state;
pub mod store;

pub use control::{control_deployment, heal};
pub use health::{
    count_lifecycles, deployments, DeploymentState, DeploymentStatus, LifecycleCounts,
};
pub use lifecycle::{Lifecycle, Transition};
pub use state::{State, StateError, WorkloadState};
pub use store::{lock_state, StateStore};
