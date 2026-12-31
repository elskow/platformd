pub mod control;
pub mod health;
pub mod lifecycle;
pub mod observe;
pub mod sleep;
pub mod state;
pub mod store;

pub use control::{
    activate, activate_with_running, control_deployment, heal, restart_deployment, warm_up,
    InstalledUnit, SleepMode,
};
pub use health::{count_lifecycles, DeploymentState, DeploymentStatus, LifecycleCounts};
pub use observe::{apply_inspected, observe_deployed, observe_recorded};
pub use platform_domain::{Lifecycle, Transition};
pub use sleep::{evict_lru_over_budget, reclaim_frozen, sleep_services, warm_sleep, SleepOutcome};
pub use state::{State, StateError, WorkloadState};
pub use store::StateStore;
