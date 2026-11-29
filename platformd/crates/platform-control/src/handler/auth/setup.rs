use super::*;

pub fn setup_page(api: &Api, request: &Request) -> Response {
    with_auth(api, |auth| {
        if !auth.accounts.is_empty() {
            return Response::redirect("/auth/login");
        }
        render(&AuthForm::setup(safe_next(request), None))
    })
}

pub fn setup_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = safe_next(request);

    if password != confirm {
        return render(&AuthForm::setup(
            next,
            Some("The two passwords do not match.".into()),
        ));
    }

    let claimed = api
        .auth
        .lock()
        .map(|auth| !auth.accounts.is_empty())
        .unwrap_or(false);
    if claimed {
        return Response::redirect("/auth/login");
    }

    let outcome = with_auth_mut(api, |auth| {
        auth.bootstrap_owner(&username, &password, crate::unix_now())?;
        match auth.login_from(&username, &password, crate::unix_now(), request.client_ip) {
            LoginOutcome::Session(id) => Ok(id),
            LoginOutcome::Rejected | LoginOutcome::Locked { .. } => {
                Err("account created but sign-in failed".to_string())
            }
        }
    });

    match outcome {
        Ok(session_id) => {
            Response::redirect(&next).with_cookie(session_cookie(&session_id, api.secure_cookies))
        }
        Err(message) => render(&AuthForm::setup(next, Some(message))),
    }
}

pub fn register_page(api: &Api, request: &Request) -> Response {
    with_auth(api, |auth| {
        if !auth.allow_registration {
            return Response::html_error(
                403,
                "Registration is closed.",
                "Ask an owner to create an account for you.",
            );
        }
        render(&AuthForm::register(safe_next(request), None))
    })
}

pub fn register_submit(api: &Api, request: &Request) -> Response {
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();
    let next = safe_next(request);

    if password != confirm {
        return render(&AuthForm::register(
            next,
            Some("The two passwords do not match.".into()),
        ));
    }

    let outcome = with_auth_mut(api, |auth| {
        if !auth.allow_registration {
            return Err("registration is closed".to_string());
        }
        let created = auth
            .accounts
            .register(&username, &password, Role::Viewer, crate::unix_now())
            .map_err(|e| e.to_string())?
            .username
            .clone();
        auth.audit.record(
            &created,
            "registered",
            Some(&created),
            None,
            crate::unix_now(),
        );
        match auth.login_from(&username, &password, crate::unix_now(), request.client_ip) {
            LoginOutcome::Session(id) => Ok(id),
            _ => Err("account created but sign-in failed".to_string()),
        }
    });

    match outcome {
        Ok(session_id) => {
            Response::redirect(&next).with_cookie(session_cookie(&session_id, api.secure_cookies))
        }
        Err(message) => render(&AuthForm::register(next, Some(message))),
    }
}
