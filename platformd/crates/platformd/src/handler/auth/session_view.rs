use super::SESSION_COOKIE;
use crate::auth::{Account, AuthState, CSRF_TTL_SECS, Role};
use crate::context::Api;
use crate::transport::{RequestInfo, Response};

pub(crate) fn with_session_view(
    api: &Api,
    request: &impl RequestInfo,
    needed: Role,
    handler: impl FnOnce(&Account, &str) -> Response,
) -> Response {
    let now = crate::unix_now();
    let Ok(guard) = api.auth.read() else {
        return Response::error(500, "auth state unavailable");
    };
    if guard.accounts.is_empty() {
        return Response::error(401, "no owner exists yet; finish /auth/setup");
    }
    let Some(session_id) = request.cookie_value(SESSION_COOKIE) else {
        return Response::error(401, "sign in required");
    };
    let Some(account) = session_account(&guard, session_id, now) else {
        return Response::error(401, "sign in required");
    };
    if account.role < needed {
        return Response::error(403, "insufficient role");
    }
    if let Some(csrf) = guard.csrf.current_str(session_id, CSRF_TTL_SECS, now) {
        api.note_read();
        return handler(account, csrf);
    }
    drop(guard);

    let Ok(mut guard) = api.auth.write() else {
        return Response::error(500, "auth state unavailable");
    };
    if guard.accounts.is_empty() {
        return Response::error(401, "no owner exists yet; finish /auth/setup");
    }
    let Some(account) = session_account(&guard, session_id, now) else {
        return Response::error(401, "sign in required");
    };
    if account.role < needed {
        return Response::error(403, "insufficient role");
    }
    let csrf = guard.issue_csrf(session_id, now);
    let Some(account) = session_account(&guard, session_id, now) else {
        return Response::error(401, "sign in required");
    };
    api.note_read();
    handler(account, &csrf)
}

fn session_account<'a>(
    guard: &'a AuthState,
    session_id: &str,
    now: u64,
) -> Option<&'a Account> {
    let account = guard.account_for(session_id, now)?;
    (!account.disabled).then_some(account)
}
