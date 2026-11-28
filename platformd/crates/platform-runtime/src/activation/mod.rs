//! Node interaction behind one port. See [`port`] for the trait, [`systemd`]
//! for the production implementation, and [`port::Recording`] for the fake.

pub mod port;
pub mod systemd;

pub use port::{Activation, ActivationError, Call, Recording};
pub use systemd::{probe_health, unit_dir, wake_path_ready, Systemd};
