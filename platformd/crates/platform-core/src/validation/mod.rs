pub mod rules;
pub mod validator;
pub mod violation;

pub use rules::{
    backup, cold_start_budget, cpu_limits, health_matches_kind, health_path, idle_timeout,
    mem_floor, no_secrets_in_env, port_matches_kind, volumes,
};
pub use validator::{check_document_size, validate, SpecValidator};
pub use violation::{
    Violation, BUDGET_LIMIT_MIB, COLD_START_SECS, IDLE_TIMEOUT_SECS, MAX_APPS, MAX_CPU,
    MAX_HEALTH_PATH_BYTES, MAX_SPEC_BYTES, PER_WORKLOAD_OVERHEAD_MIB,
};

use crate::app::App;

pub fn check(app: &App) -> Result<(), Violation> {
    port_matches_kind(app)?;
    health_matches_kind(app)?;
    mem_floor(app)?;
    cpu_limits(app)?;
    idle_timeout(app)?;
    cold_start_budget(app)?;
    health_path(app)?;
    no_secrets_in_env(app)?;
    volumes(app)?;
    backup(app)?;
    Ok(())
}
