//! HTTP request/response values used by the synchronous business handlers.
//!
//! The wire protocol is hyper's: the axum server parses requests and serializes
//! responses. These types are the internal DTO the route adapter builds for a
//! handler; form and query parsing live here because the handlers speak forms.

pub mod protocol;

pub use protocol::{query_value_cow, Request, RequestInfo, Response, MAX_BODY_BYTES};
