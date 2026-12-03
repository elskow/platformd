use crate::auth::account::{validate_password, Role};
use crate::auth::accounts::MIN_PASSWORD_LEN;
use crate::context::Api;
use crate::context::Session;
use crate::handler::{require_page, verify_csrf};
use crate::transport::{Request, Response};

pub fn page(api: &Api, request: &Request) -> Response {
    let _owner = match require_page(api, request, Role::Owner) {
        Ok(current) => current,
        Err(response) => return response,
    };
    crate::handler::spa_shell()
}

pub fn delete_confirm(api: &Api, request: &Request, _target: &str) -> Response {
    let _owner = match require_page(api, request, Role::Owner) {
        Ok(current) => current,
        Err(response) => return response,
    };
    crate::handler::spa_shell()
}

pub fn create(api: &Api, request: &Request) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();

    let outcome = mutate(api, &actor, |auth| {
        let created = auth
            .accounts
            .register(&username, &password, Role::Viewer, crate::unix_now())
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
    });

    match outcome {
        Ok(name) => back(Some(&format!("Created {name}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub fn set_role(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    if actor.account.username == target {
        return back(None, Some("You cannot change your own role."));
    }
    let raw = request.form("role").unwrap_or_default();
    let role = match raw.parse::<Role>() {
        Ok(role) => role,
        Err(e) => return back(None, Some(&e.to_string())),
    };

    let outcome = mutate(api, &actor, |auth| {
        auth.accounts
            .set_role(target, role)
            .map_err(|e| e.to_string())?;
        auth.audit.record(
            &actor.account.username,
            "set role",
            Some(target),
            Some(role.as_str()),
            crate::unix_now(),
        );
        Ok(())
    });

    match outcome {
        Ok(()) => back(Some(&format!("{target} is now {role}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub fn toggle(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    if actor.account.username == target {
        return back(None, Some("You cannot disable yourself."));
    }

    let outcome = mutate(api, &actor, |auth| {
        let disabled = auth.accounts.get(target).is_some_and(|a| a.disabled);
        if disabled {
            auth.accounts.enable(target)
        } else {
            auth.accounts.disable(target)
        }
        .map_err(|e| e.to_string())?;
        if !disabled {
            auth.sessions.remove_user(target);
        }
        auth.audit.record(
            &actor.account.username,
            if disabled {
                "enabled user"
            } else {
                "disabled user"
            },
            Some(target),
            None,
            crate::unix_now(),
        );
        Ok(!disabled)
    });

    match outcome {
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

pub fn delete(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    if actor.account.username == target {
        return back(None, Some("You cannot delete yourself."));
    }

    let outcome = mutate(api, &actor, |auth| {
        auth.accounts
            .remove(target)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        auth.sessions.remove_user(target);
        auth.audit.record(
            &actor.account.username,
            "deleted user",
            Some(target),
            None,
            crate::unix_now(),
        );
        Ok(())
    });

    match outcome {
        Ok(()) => back(Some(&format!("Deleted {target}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub fn reset_password(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(response) = verify_csrf(api, request, &actor) {
        return response;
    }
    let password = request.form("password").unwrap_or_default();
    if let Err(e) = validate_password(&password, MIN_PASSWORD_LEN) {
        return back(None, Some(&e.to_string()));
    }

    let outcome = mutate(api, &actor, |auth| {
        auth.accounts
            .set_password(target, &password)
            .map_err(|e| e.to_string())?;
        auth.sessions.remove_user(target);
        auth.audit.record(
            &actor.account.username,
            "reset password",
            Some(target),
            Some("sessions revoked"),
            crate::unix_now(),
        );
        Ok(())
    });

    match outcome {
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
    Response::redirect(&crate::urls::with_flash(crate::urls::USERS, notice, error))
}

fn mutate<T>(
    api: &Api,
    actor: &Session,
    f: impl FnOnce(&mut crate::auth::AuthState) -> Result<T, String>,
) -> Result<T, String> {
    let _ = actor;
    let mut guard = api
        .auth
        .write()
        .map_err(|_| "auth state unavailable".to_string())?;
    let result = f(&mut guard);
    drop(guard);
    if result.is_ok() {
        // Writes only the components whose revision advanced.
        crate::handler::auth::persist(api);
    }
    result
}

pub fn create_user(
    api: &Api,
    actor: &Session,
    username: &str,
    password: &str,
) -> Result<String, String> {
    let username = username.to_string();
    let password = password.to_string();
    mutate(api, actor, |auth| {
        let created = auth
            .accounts
            .register(&username, &password, Role::Viewer, crate::unix_now())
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
    let target = target.to_string();
    mutate(api, actor, |auth| {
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
    let target = target.to_string();
    mutate(api, actor, |auth| {
        let disabled = auth.accounts.get(&target).is_some_and(|a| a.disabled);
        if disabled {
            auth.accounts.enable(&target)
        } else {
            auth.accounts.disable(&target)
        }
        .map_err(|e| e.to_string())?;
        if !disabled {
            auth.sessions.remove_user(&target);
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

pub fn set_user_password(
    api: &Api,
    actor: &Session,
    target: &str,
    password: &str,
) -> Result<(), String> {
    validate_password(password, MIN_PASSWORD_LEN).map_err(|e| e.to_string())?;
    let target = target.to_string();
    let password = password.to_string();
    mutate(api, actor, |auth| {
        auth.accounts
            .set_password(&target, &password)
            .map_err(|e| e.to_string())?;
        auth.sessions.remove_user(&target);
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
