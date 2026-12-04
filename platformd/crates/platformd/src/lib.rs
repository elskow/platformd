pub mod adapters;
pub mod appform;
pub mod assets;
pub mod auth;
pub mod backup;
pub mod context;
pub mod effects;
pub mod form;
pub mod guidance;
pub mod handler;
pub mod history;
pub mod images;
pub mod presets;
pub mod reconcile;
pub mod registry;
pub mod runtime;
pub mod server;
pub mod trace;
pub mod transport;
pub mod urls;
pub mod views;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
