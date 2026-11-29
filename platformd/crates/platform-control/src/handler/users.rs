use crate::auth::account::{validate_password, Role};
use crate::auth::accounts::MIN_PASSWORD_LEN;
use crate::context::Api;
use crate::context::Session;
use crate::handler::{nav_for, require_page, verify_csrf};
use crate::transport::{Request, Response};
use askama::Template;

pub fn page(api: &Api, request: &Request) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    render(api, &actor, None, None)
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
        Ok(name) => render(api, &actor, Some(format!("Created {name}.")), None),
        Err(message) => render(api, &actor, None, Some(message)),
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
        return render(
            api,
            &actor,
            None,
            Some("You cannot change your own role.".into()),
        );
    }
    let raw = request.form("role").unwrap_or_default();
    let role = match raw.parse::<Role>() {
        Ok(role) => role,
        Err(e) => return render(api, &actor, None, Some(e.to_string())),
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
        Ok(()) => render(api, &actor, Some(format!("{target} is now {role}.")), None),
        Err(message) => render(api, &actor, None, Some(message)),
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
        return render(
            api,
            &actor,
            None,
            Some("You cannot disable yourself.".into()),
        );
    }

    let outcome = mutate(api, &actor, |auth| {
        let disabled = auth
            .accounts
            .get(target)
            .map(|a| a.disabled)
            .unwrap_or(false);
        auth.accounts
            .set_disabled(target, !disabled)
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
        Ok(now_disabled) => render(
            api,
            &actor,
            Some(format!(
                "{target} is now {}.",
                if now_disabled { "disabled" } else { "enabled" }
            )),
            None,
        ),
        Err(message) => render(api, &actor, None, Some(message)),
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
        return render(
            api,
            &actor,
            None,
            Some("You cannot delete yourself.".into()),
        );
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
        Ok(()) => render(api, &actor, Some(format!("Deleted {target}.")), None),
        Err(message) => render(api, &actor, None, Some(message)),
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
        return render(api, &actor, None, Some(e.to_string()));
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
        Ok(()) => render(
            api,
            &actor,
            Some(format!(
                "Password reset for {target}; their sessions were signed out."
            )),
            None,
        ),
        Err(message) => render(api, &actor, None, Some(message)),
    }
}

fn mutate<T>(
    api: &Api,
    actor: &Session,
    f: impl FnOnce(&mut crate::auth::AuthState) -> Result<T, String>,
) -> Result<T, String> {
    let _ = actor;
    let mut guard = api
        .auth
        .lock()
        .map_err(|_| "auth state unavailable".to_string())?;
    let before = (guard.accounts.clone(), guard.audit.clone());
    let result = f(&mut guard);
    if result.is_ok() && (guard.accounts != before.0 || guard.audit != before.1) {
        let accounts_path = api.home.join(&api.config.paths.accounts);
        let audit_path = api.home.join(&api.config.paths.audit);
        if let Err(e) = guard.accounts.store(&accounts_path) {
            eprintln!("platformd: cannot store accounts: {e}");
        }
        if let Err(e) = guard.audit.store(&audit_path) {
            eprintln!("platformd: cannot store audit log: {e}");
        }
        let sessions_path = api.home.join(&api.config.paths.sessions);
        if let Err(e) = guard.sessions.store(&sessions_path) {
            eprintln!("platformd: cannot store sessions: {e}");
        }
    }
    result
}

fn render(api: &Api, actor: &Session, notice: Option<String>, error: Option<String>) -> Response {
    let accounts = match api.auth.lock() {
        Ok(auth) => auth.accounts.clone(),
        Err(_) => return Response::error(500, "auth state unavailable"),
    };
    let page = crate::views::users::build(
        nav_for(actor, "users"),
        &accounts,
        &actor.account.username,
        notice,
        error,
    );
    match page.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}

pub fn delete_confirm(api: &Api, request: &Request, target: &str) -> Response {
    let actor = match require_page(api, request, Role::Owner) {
        Ok(session) => session,
        Err(response) => return response,
    };
    let page = crate::views::ConfirmPage::build(
        nav_for(&actor, "users"),
        format!("Delete {target}?"),
        format!("This removes {target}'s account and signs them out."),
        "Delete user".to_string(),
        crate::urls::user_delete(target),
        crate::urls::USERS.to_string(),
    );
    match page.render() {
        Ok(html) => Response::html(html),
        Err(error) => Response::server_error(error),
    }
}
