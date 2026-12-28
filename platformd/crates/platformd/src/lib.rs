pub mod auth;
pub mod cli;
pub mod context;
pub mod handler;
pub mod history;
pub mod proxy;
pub mod reconcile;
pub mod registry;
pub mod runtime;
pub mod server;
pub mod trace;
pub mod transport;
pub mod views;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
