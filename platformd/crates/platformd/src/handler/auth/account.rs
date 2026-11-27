use super::*;

pub fn account_page(api: &Api, request: &Request) -> Response {
    let current = crate::session!(crate::handler::extract::viewer(api, request));
    render_account(api, &current, None, None)
}

pub fn account_password(api: &Api, request: &Request) -> Response {
    let current = crate::session!(crate::handler::extract::viewer_csrf(api, request));

    let current_password = request.form("current").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let confirm = request.form("confirm").unwrap_or_default();

    if password != confirm {
        return render_account(
            api,
            &current,
            None,
            Some("The two passwords do not match.".into()),
        );
    }
    if let Err(e) =
        crate::auth::account::validate_password(&password, crate::auth::accounts::MIN_PASSWORD_LEN)
    {
        return render_account(api, &current, None, Some(e.to_string()));
    }
    if !password::verify(&current_password, &current.account.password_hash) {
        return render_account(
            api,
            &current,
            None,
            Some("Current password is wrong.".into()),
        );
    }

    let outcome = with_auth_mut(api, |auth| {
        auth.accounts
            .set_password(&current.account.username, &password)
            .map_err(|e| e.to_string())?;
        auth.sessions.remove_user(&current.account.username);
        auth.audit.record(
            &current.account.username,
            "changed their password",
            None,
            Some("all sessions were signed out"),
            crate::unix_now(),
        );
        Ok(())
    });

    match outcome {
        Ok(()) => Response::redirect("/auth/login").with_cookie(clear_cookie(api.secure_cookies)),
        Err(message) => render_account(api, &current, None, Some(message)),
    }
}

fn render_account(
    _api: &Api,
    current: &Session,
    notice: Option<String>,
    error: Option<String>,
) -> Response {
    let page = AccountPage::build(nav_for(current, "account"), &current.account, notice, error);
    match page.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
}
