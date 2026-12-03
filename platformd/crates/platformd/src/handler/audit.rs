use crate::auth::account::Role;
use crate::context::Api;
use crate::handler::require_page;
use crate::transport::{Request, Response};

pub fn page(api: &Api, request: &Request) -> Response {
    let _owner = match require_page(api, request, Role::Owner) {
        Ok(current) => current,
        Err(response) => return response,
    };
    crate::handler::spa_shell()
}
