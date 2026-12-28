mod handle;
mod server;
mod upstream;
mod wake;

pub use handle::{routes_for, Proxy, Route};
use std::sync::Arc;

pub fn spawn(api: Arc<crate::context::Api>) {
    tokio::spawn(server::run(api));
}
