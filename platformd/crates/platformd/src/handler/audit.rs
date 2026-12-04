use crate::auth::account::Role;
use crate::context::Api;
use crate::handler::{require_page, Guarded};
use crate::transport::Request;

pub fn page(api: &Api, request: &Request) -> Guarded {
    let _owner = require_page(api, request, Role::Owner)?;
    Ok(crate::handler::spa_shell())
}
