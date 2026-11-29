pub mod appform;
pub mod auth;
pub mod backup;
pub mod context;
pub mod form;
pub mod guidance;
pub mod handler;
pub mod history;
pub mod images;
pub mod presets;
pub mod reconcile;
pub mod registry;
pub mod transport;
pub mod urls;
pub mod views;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
