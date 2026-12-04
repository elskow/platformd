use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::apps::audit_record;
use crate::handler::routing::{Ctx, Method, Pattern, Route};
use crate::handler::Guarded;
use crate::registry::{api_host, auth_keys, real_fetch, FetchRequest, FetchResponse};
use crate::transport::Response;
use std::path::PathBuf;

fn auth_path(api: &Api) -> PathBuf {
    api.registry_auth_path()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "every routed handler shares the Guarded contract so the dispatcher settles uniformly"
)]
pub(crate) fn page(_ctx: &Ctx<'_>) -> Guarded {
    Ok(crate::handler::spa_shell())
}

fn back(notice: Option<&str>, error: Option<&str>) -> Response {
    Response::redirect(&crate::urls::with_flash(
        crate::urls::REGISTRIES,
        notice,
        error,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    Yes,
    No,
}

pub(crate) fn add(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let request = ctx.request;
    let host = request.form("host").unwrap_or_default();
    let username = request.form("username").unwrap_or_default();
    let password = request.form("password").unwrap_or_default();
    let verify = if request.form("verify").is_some() {
        Verify::Yes
    } else {
        Verify::No
    };
    Ok(
        match add_credentials(ctx.api, actor, &host, &username, &password, verify) {
            Ok(host) => back(Some(&format!("Saved credentials for {host}.")), None),
            Err(message) => back(None, Some(&message)),
        },
    )
}

pub fn add_credentials(
    api: &Api,
    actor: &Session,
    raw_host: &str,
    raw_username: &str,
    password: &str,
    verify: Verify,
) -> Result<String, String> {
    let host = raw_host.trim().to_lowercase();
    let username = raw_username.trim().to_string();
    if host.is_empty() || username.is_empty() || password.is_empty() {
        return Err("host, username, and password are all required".to_string());
    }
    if !valid_host(&host) {
        return Err(format!("{host:?} is not a registry host"));
    }
    let auth = crate::runtime::registry_auth::basic_auth(&username, password);
    if matches!(verify, Verify::Yes) {
        probe(&host, &auth, &real_fetch)?;
    }
    let path = auth_path(api);
    let mut file = crate::runtime::registry_auth::load(&path).map_err(|e| e.to_string())?;
    for key in auth_keys(&host) {
        file.insert(&key, auth.clone());
    }
    crate::runtime::registry_auth::store(&path, &file).map_err(|e| e.to_string())?;
    audit_record(api, &actor.account.username, "added registry", &host, None);
    Ok(host)
}

pub(crate) fn remove(ctx: &Ctx<'_>) -> Guarded {
    let actor = ctx.session()?;
    let request = ctx.request;
    let host = request.form("host").unwrap_or_default();
    Ok(match remove_credentials(ctx.api, actor, &host) {
        Ok(host) => back(Some(&format!("Removed credentials for {host}.")), None),
        Err(message) => back(None, Some(&message)),
    })
}

pub fn remove_credentials(api: &Api, actor: &Session, raw_host: &str) -> Result<String, String> {
    let host = raw_host.trim().to_lowercase();
    let path = auth_path(api);
    let mut file = crate::runtime::registry_auth::load(&path).map_err(|e| e.to_string())?;
    let mut removed = false;
    for key in auth_keys(&host) {
        removed |= file.remove(&key);
    }
    if !removed {
        return Err(format!("No credentials stored for {host}."));
    }
    crate::runtime::registry_auth::store(&path, &file).map_err(|e| e.to_string())?;
    audit_record(
        api,
        &actor.account.username,
        "removed registry",
        &host,
        None,
    );
    Ok(host)
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && !host.contains("://")
        && !host.contains('/')
        && !host.chars().any(char::is_whitespace)
}

fn probe(
    host: &str,
    auth: &str,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
) -> Result<(), String> {
    let response = fetch(FetchRequest {
        url: format!("https://{}/v2/", api_host(host)),
        headers: vec![("Authorization".to_string(), format!("Basic {auth}"))],
    })?;
    match response.status {
        200 => Ok(()),
        401 => Err("the registry rejected that username or password".to_string()),
        status => Err(format!(
            "the registry answered HTTP {status}; uncheck verify to store anyway"
        )),
    }
}

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::page(
            Method::Get,
            Pattern::exact("/admin/registries"),
            Role::Owner,
            page,
        ),
        Route::page(
            Method::Post,
            Pattern::exact("/admin/registries/add"),
            Role::Owner,
            add,
        ),
        Route::page(
            Method::Post,
            Pattern::exact("/admin/registries/remove"),
            Role::Owner,
            remove,
        ),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn respond(
        calls: &RefCell<Vec<FetchRequest>>,
        status: u16,
    ) -> impl Fn(FetchRequest) -> Result<FetchResponse, String> + '_ {
        move |request: FetchRequest| {
            calls.borrow_mut().push(request);
            Ok(FetchResponse {
                status,
                headers: Vec::new(),
                body: String::new(),
            })
        }
    }

    #[test]
    fn probe_accepts_a_200_and_sends_basic_auth() {
        let calls = RefCell::new(Vec::new());
        probe("ghcr.io", "dXNlcjpwYXNz", &respond(&calls, 200)).expect("probe");
        let sent = &calls.borrow()[0];
        assert_eq!(sent.url, "https://ghcr.io/v2/");
        assert!(sent
            .headers
            .iter()
            .any(|(name, value)| { name == "Authorization" && value == "Basic dXNlcjpwYXNz" }));
    }

    #[test]
    fn probe_names_rejected_credentials() {
        let calls = RefCell::new(Vec::new());
        let error = probe("ghcr.io", "bogus", &respond(&calls, 401)).expect_err("401");
        assert!(error.contains("rejected"), "{error}");
    }

    #[test]
    fn probe_suggests_skipping_verify_on_odd_status() {
        let calls = RefCell::new(Vec::new());
        let error = probe("x.io", "bogus", &respond(&calls, 500)).expect_err("500");
        assert!(error.contains("uncheck verify"), "{error}");
    }

    #[test]
    fn probe_passes_network_errors_through() {
        let failed = |_: FetchRequest| -> Result<FetchResponse, String> {
            Err("cannot resolve x.io".to_string())
        };
        let error = probe("x.io", "bogus", &failed).expect_err("network");
        assert!(error.contains("cannot resolve"), "{error}");
    }
}
