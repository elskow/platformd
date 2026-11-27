use crate::auth::Role;
use crate::context::{Api, Session};
use crate::transport::{Request, Response};

use super::auth::{require_page, verify_csrf};

pub fn viewer(api: &Api, request: &Request) -> Result<Session, Response> {
    require_page(api, request, Role::Viewer)
}

pub fn operator(api: &Api, request: &Request) -> Result<Session, Response> {
    require_page(api, request, Role::Operator)
}

pub fn owner(api: &Api, request: &Request) -> Result<Session, Response> {
    require_page(api, request, Role::Owner)
}

pub fn viewer_csrf(api: &Api, request: &Request) -> Result<Session, Response> {
    let current = viewer(api, request)?;
    verify_csrf(api, request, &current)?;
    Ok(current)
}

pub fn operator_csrf(api: &Api, request: &Request) -> Result<Session, Response> {
    let current = operator(api, request)?;
    verify_csrf(api, request, &current)?;
    Ok(current)
}

pub fn owner_csrf(api: &Api, request: &Request) -> Result<Session, Response> {
    let current = owner(api, request)?;
    verify_csrf(api, request, &current)?;
    Ok(current)
}

/// Resolves a permission check into a session, or returns the refusal response.
/// Handlers stay `-> Response`, so a plain `?` is not available to them.
#[macro_export]
macro_rules! session {
    ($check:expr) => {
        match $check {
            Ok(session) => session,
            Err(response) => return response,
        }
    };
}
