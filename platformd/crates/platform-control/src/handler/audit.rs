use crate::auth::account::Role;
use crate::context::Api;
use crate::handler::{nav_for, require_page};
use crate::transport::{Request, Response};
use crate::views::AuditPage;
use askama::Template;

pub const PAGE_LIMIT: usize = 200;

pub fn page(api: &Api, request: &Request) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    let log = match api.auth.lock() {
        Ok(auth) => auth.audit.clone(),
        Err(_) => return Response::error(500, "auth state unavailable"),
    };
    let view = AuditPage::build(nav_for(&actor, "audit"), &log, PAGE_LIMIT);
    match view.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}
