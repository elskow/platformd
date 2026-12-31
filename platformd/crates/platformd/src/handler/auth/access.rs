use super::{forbidden, login_redirect, request_account, Role};
use crate::context::Api;
use crate::transport::{RequestInfo, Response};

pub(crate) fn root_access(api: &Api, request: &impl RequestInfo) -> Result<bool, Response> {
    let guard = api
        .auth
        .read()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    if guard.accounts.is_empty() {
        return Err(Response::redirect("/auth/setup"));
    }
    Ok(request_account(&guard, request, crate::unix_now()).is_some())
}

pub fn signed_in(api: &Api, request: &impl RequestInfo) -> bool {
    api.auth
        .read()
        .is_ok_and(|guard| request_account(&guard, request, crate::unix_now()).is_some())
}

pub(crate) fn require_page_access(
    api: &Api,
    request: &impl RequestInfo,
    needed: Role,
) -> Result<(), Response> {
    let guard = api
        .auth
        .read()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    if guard.accounts.is_empty() {
        return Err(Response::redirect("/auth/setup"));
    }
    let Some((account, _)) = request_account(&guard, request, crate::unix_now()) else {
        return Err(login_redirect(request));
    };
    if account.role >= needed {
        return Ok(());
    }
    Err(if request.method_str() == "GET" {
        forbidden::page(account.role, &account.username, needed)
    } else {
        Response::error(
            403,
            "You do not have access to that. This page needs a higher role.",
        )
    })
}

pub(crate) fn require_api_read(
    api: &Api,
    request: &impl RequestInfo,
    needed: Role,
) -> Result<(), Response> {
    require_api_role(api, request, needed).map(|_| ())
}

pub(crate) fn require_api_role(
    api: &Api,
    request: &impl RequestInfo,
    needed: Role,
) -> Result<Role, Response> {
    let guard = api
        .auth
        .read()
        .map_err(|_| Response::error(500, "auth state unavailable"))?;
    if guard.accounts.is_empty() {
        return Err(Response::error(
            401,
            "no owner exists yet; finish /auth/setup",
        ));
    }
    let Some((account, _)) = request_account(&guard, request, crate::unix_now()) else {
        return Err(Response::error(401, "sign in required"));
    };
    if account.role >= needed {
        Ok(account.role)
    } else {
        Err(Response::error(403, "insufficient role"))
    }
}
