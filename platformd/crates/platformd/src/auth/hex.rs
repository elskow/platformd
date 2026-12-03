//! Lowercase hex encoding for session ids and CSRF tokens.

use std::fmt::Write as _;

/// Lowercase hex for a byte slice.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing to a String cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}
