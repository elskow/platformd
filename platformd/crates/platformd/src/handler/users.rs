use crate::auth::account::{validate_password, Role};
use crate::auth::accounts::MIN_PASSWORD_LEN;
use crate::context::Api;
use crate::context::Session;
use crate::handler::routing::{Ctx, Method, Pattern, Route};
use crate::handler::Guarded;
use crate::transport::Response;

#[expect(
    clippy::unnecessary_wraps,
    reason = "every routed handler shares the Guarded contract so the dispatcher settles uniformly"
)]
pub(crate) fn page(_ctx: &Ctx<'_>) -> Guarded {
    Ok(crate::handler::spa_shell())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "every routed handler shares the Guarded contract so the dispatcher settles uniformly"
)]
pub(crate) fn delete_confirm(_ctx: &Ctx<'_>) -> Guarded {
    Ok(crate::handler::spa_shell())
}

pub(crate) fn create(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let request = ctx.request;
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();

    let outcome = mutate(ctx.api, actor, |auth| {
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

    Ok(match outcome {
        Ok(name) => back(Some(&format!("Created {name}.")), None),
        Err(message) => back(None, Some(&message)),
    })
}

pub(crate) fn set_role(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let request = ctx.request;
    let target = ctx.param()?;
    if actor.account.username == target {
        return Ok(back(None, Some("You cannot change your own role.")));
    }
    let raw = request.form("role").unwrap_or_default();
    let role = match raw.parse::<Role>() {
        Ok(role) => role,
        Err(e) => return Ok(back(None, Some(&e.to_string()))),
    };

    let outcome = mutate(ctx.api, actor, |auth| {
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

    Ok(match outcome {
        Ok(()) => back(Some(&format!("{target} is now {role}.")), None),
        Err(message) => back(None, Some(&message)),
    })
}

pub(crate) fn toggle(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let target = ctx.param()?;
    if actor.account.username == target {
        return Ok(back(None, Some("You cannot disable yourself.")));
    }

    let outcome = mutate(ctx.api, actor, |auth| {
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

    Ok(match outcome {
        Ok(now_disabled) => back(
            Some(&format!(
                "{target} is now {}.",
                if now_disabled { "disabled" } else { "enabled" }
            )),
            None,
        ),
        Err(message) => back(None, Some(&message)),
    })
}

pub(crate) fn delete(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let target = ctx.param()?;
    if actor.account.username == target {
        return Ok(back(None, Some("You cannot delete yourself.")));
    }

    let outcome = mutate(ctx.api, actor, |auth| {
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

    Ok(match outcome {
        Ok(()) => back(Some(&format!("Deleted {target}.")), None),
        Err(message) => back(None, Some(&message)),
    })
}

pub(crate) fn reset_password(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let request = ctx.request;
    let target = ctx.param()?;
    let password = request.form("password").unwrap_or_default();
    if let Err(e) = validate_password(&password, MIN_PASSWORD_LEN) {
        return Ok(back(None, Some(&e.to_string())));
    }

    let outcome = mutate(ctx.api, actor, |auth| {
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

    Ok(match outcome {
        Ok(()) => back(
            Some(&format!(
                "Password reset for {target}; their sessions were signed out."
            )),
            None,
        ),
        Err(message) => back(None, Some(&message)),
    })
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

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::page(
            Method::Get,
            Pattern::exact("/admin/users"),
            Role::Owner,
            page,
        ),
        Route::page(
            Method::Get,
            Pattern::one("/admin/users/", "/delete"),
            Role::Owner,
            delete_confirm,
        ),
        Route::page(
            Method::Post,
            Pattern::exact("/admin/users/create"),
            Role::Owner,
            create,
        ),
        Route::page(
            Method::Post,
            Pattern::one("/admin/users/", "/role"),
            Role::Owner,
            set_role,
        ),
        Route::page(
            Method::Post,
            Pattern::one("/admin/users/", "/toggle"),
            Role::Owner,
            toggle,
        ),
        Route::page(
            Method::Post,
            Pattern::one("/admin/users/", "/delete"),
            Role::Owner,
            delete,
        ),
        Route::page(
            Method::Post,
            Pattern::one("/admin/users/", "/password"),
            Role::Owner,
            reset_password,
        ),
    ]
}
