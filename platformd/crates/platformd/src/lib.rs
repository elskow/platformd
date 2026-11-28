pub mod admin;
pub mod appform;
pub mod auth;
pub mod backup;
pub mod context;
pub mod guidance;
pub mod handler;
pub mod history;
pub mod reconcile;
pub mod routes_paths;
pub mod state;
pub mod store;
pub mod transport;
pub mod views;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
