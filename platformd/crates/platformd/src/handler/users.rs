use crate::auth::account::{validate_password, Role};
use crate::auth::accounts::MIN_PASSWORD_LEN;
use crate::context::{Api, Session};
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};

pub(crate) fn create(api: &Api, request: &Request) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();

    match create_user(api, &actor, &username, &password) {
        Ok(name) => back(Some(&format!("Created {name}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub(crate) fn set_role(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    if actor.account.username == target {
        return back(None, Some("You cannot change your own role."));
    }
    let raw = request.form("role").unwrap_or_default();
    let role = match raw.parse::<Role>() {
        Ok(role) => role,
        Err(e) => return back(None, Some(&e.to_string())),
    };

    match set_user_role(api, &actor, target, role) {
        Ok(()) => back(Some(&format!("{target} is now {role}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub(crate) fn toggle(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    match toggle_user(api, &actor, target) {
        Ok(now_disabled) => back(
            Some(&format!(
                "{target} is now {}.",
                if now_disabled { "disabled" } else { "enabled" }
            )),
            None,
        ),
        Err(message) => back(None, Some(&message)),
    }
}

pub(crate) fn delete(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    match delete_user(api, &actor, target) {
        Ok(()) => back(Some(&format!("Deleted {target}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub(crate) fn reset_password(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let password = request.form("password").unwrap_or_default();

    match set_user_password(api, &actor, target, &password) {
        Ok(()) => back(
            Some(&format!(
                "Password reset for {target}; their sessions were signed out."
            )),
            None,
        ),
        Err(message) => back(None, Some(&message)),
    }
}

fn back(notice: Option<&str>, error: Option<&str>) -> Response {
    Response::redirect(&crate::handler::urls::with_flash(
        crate::handler::urls::USERS,
        notice,
        error,
    ))
}

pub fn create_user(
    api: &Api,
    actor: &Session,
    username: &str,
    password: &str,
) -> Result<String, String> {
    let username = crate::auth::account::validate_username(username).map_err(|e| e.to_string())?;
    validate_password(password, MIN_PASSWORD_LEN).map_err(|e| e.to_string())?;
    let taken = api
        .auth
        .read()
        .map_err(|_| "auth state unavailable".to_string())?
        .accounts
        .get(&username)
        .is_some();
    if taken {
        return Err(crate::auth::AccountError::UsernameTaken(username).to_string());
    }
    let hash = crate::auth::hash_password(password)
        .map_err(|_| "password hashing is temporarily unavailable".to_string())?;
    crate::handler::auth::with_auth_mut(api, |auth| {
        let created = auth
            .accounts
            .register_hashed(&username, hash, Role::Viewer, crate::unix_now())
            .map_err(|e| e.to_string())?
            .username
            .clone();
        auth.audit.record(
            &actor.account.username,
            "created user",
            Some(&created),
            Some("role viewer"),
            crate::unix_now(),
        );
        Ok(created)
    })
}

pub fn set_user_role(api: &Api, actor: &Session, target: &str, role: Role) -> Result<(), String> {
    let target = target.trim().to_ascii_lowercase();
    if actor.account.username == target {
        return Err("You cannot change your own role.".to_string());
    }
    crate::handler::auth::with_auth_mut(api, |auth| {
        auth.accounts
            .set_role(&target, role)
            .map_err(|e| e.to_string())?;
        auth.audit.record(
            &actor.account.username,
            "set role",
            Some(&target),
            Some(role.as_str()),
            crate::unix_now(),
        );
        Ok(())
    })
}

pub fn toggle_user(api: &Api, actor: &Session, target: &str) -> Result<bool, String> {
    let target = target.trim().to_ascii_lowercase();
    if actor.account.username == target {
        return Err("You cannot disable yourself.".to_string());
    }
    crate::handler::auth::with_auth_mut(api, |auth| {
        let disabled = auth
            .accounts
            .get(&target)
            .ok_or_else(|| crate::auth::AccountError::NotFound(target.clone()).to_string())?
            .disabled;
        if disabled {
            auth.accounts.enable(&target)
        } else {
            auth.accounts.disable(&target)
        }
        .map_err(|e| e.to_string())?;
        if !disabled {
            auth.revoke_user_sessions(&target);
        }
        auth.audit.record(
            &actor.account.username,
            if disabled {
                "enabled user"
            } else {
                "disabled user"
            },
            Some(&target),
            None,
            crate::unix_now(),
        );
        Ok(!disabled)
    })
}

pub fn delete_user(api: &Api, actor: &Session, target: &str) -> Result<(), String> {
    let target = target.trim().to_ascii_lowercase();
    if actor.account.username == target {
        return Err("You cannot delete yourself.".to_string());
    }
    crate::handler::auth::with_auth_mut(api, |auth| {
        auth.accounts
            .remove(&target)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        auth.revoke_user_sessions(&target);
        auth.audit.record(
            &actor.account.username,
            "deleted user",
            Some(&target),
            None,
            crate::unix_now(),
        );
        Ok(())
    })
}

pub fn set_user_password(
    api: &Api,
    actor: &Session,
    target: &str,
    password: &str,
) -> Result<(), String> {
    let target = target.trim().to_ascii_lowercase();
    validate_password(password, MIN_PASSWORD_LEN).map_err(|e| e.to_string())?;
    let exists = api
        .auth
        .read()
        .map_err(|_| "auth state unavailable".to_string())?
        .accounts
        .get(&target)
        .is_some();
    if !exists {
        return Err(crate::auth::AccountError::NotFound(target).to_string());
    }
    let hash = crate::auth::hash_password(password)
        .map_err(|_| "password hashing is temporarily unavailable".to_string())?;
    crate::handler::auth::with_auth_mut(api, |auth| {
        auth.accounts
            .set_password_hashed(&target, hash)
            .map_err(|e| e.to_string())?;
        auth.revoke_user_sessions(&target);
        auth.audit.record(
            &actor.account.username,
            "reset password",
            Some(&target),
            Some("sessions revoked"),
            crate::unix_now(),
        );
        Ok(())
    })
}
