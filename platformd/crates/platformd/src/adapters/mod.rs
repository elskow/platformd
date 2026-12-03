//! The layer that actually touches the machine: process spawns and file writes
//! outside the state directory.
//!
//! Handlers and views must not reach into this module directly; they depend on
//! the traits in [`crate::effects`] and are handed an implementation at the call
//! site. `tests/architecture.rs` enforces the first half of that rule.

pub mod podman;
