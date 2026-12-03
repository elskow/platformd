//! Declared capabilities: traits only.
//!
//! Nothing here may spawn a process, touch the filesystem or open a socket — the
//! implementations live in [`crate::adapters`]. This is the seam a test replaces
//! to exercise orchestration without a node.

pub mod snapshots;
