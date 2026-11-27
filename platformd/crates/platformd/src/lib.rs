pub mod admin;
pub mod appform;
pub mod auth;
pub mod backup;
pub mod config;
pub mod context;
pub mod git;
pub mod guidance;
pub mod handler;
pub mod helper;
pub mod history;
pub mod install;
pub mod metrics;
pub mod preflight;
pub mod reconcile;
pub mod repo;
pub mod routes;
pub mod routes_paths;
pub mod snapshot;
pub mod state;
pub mod store;
pub mod transport;
pub mod units;
pub mod views;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
