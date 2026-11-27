pub mod admin;
pub mod api;
pub mod appform;
pub mod auth;
pub mod backup;
pub mod config;
pub mod git;
pub mod helper;
pub mod history;
pub mod http;
pub mod install;
pub mod metrics;
pub mod preflight;
pub mod reconcile;
pub mod repo;
pub mod routes;
pub mod snapshot;
pub mod state;
pub mod units;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
