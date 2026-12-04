use crate::auth::Role;
use crate::context::Api;
use crate::handler::require_api_write;
use crate::transport::{Request, Response};

pub(super) fn with_role(
    request: &Request,
    api: &Api,
    needed: Role,
    handler: impl FnOnce(&Api) -> Response,
) -> Response {
    with_session(request, api, needed, |api, _| handler(api))
}

pub(super) fn with_session(
    request: &Request,
    api: &Api,
    needed: Role,
    handler: impl FnOnce(&Api, &crate::context::Session) -> Response,
) -> Response {
    if request.method != "GET" && !request.same_origin() {
        return Response::error(403, "bad origin");
    }
    match require_api_write(api, request, needed) {
        Ok(current) => {
            if request.method == "GET" {
                api.note_read();
            }
            handler(api, &current)
        }
        Err(response) => response,
    }
}
