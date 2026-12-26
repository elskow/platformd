use crate::auth::Role;
use crate::context::Api;
use crate::context::Session;
use crate::handler::apps::audit_record;
use crate::handler::auth::require_page_csrf;
use crate::registry::{api_host, auth_keys, real_fetch, FetchRequest, FetchResponse};
use crate::transport::{Request, Response};
use std::path::PathBuf;

fn auth_path(api: &Api) -> PathBuf {
    api.registry_auth_path()
}

fn back(notice: Option<&str>, error: Option<&str>) -> Response {
    Response::redirect(&crate::handler::urls::with_flash(
        crate::handler::urls::REGISTRIES,
        notice,
        error,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    Yes,
    No,
}

pub(crate) fn add(api: &Api, request: &Request) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let form = request.form_map();
    let host = form.get("host").cloned().unwrap_or_default();
    let username = form.get("username").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    let verify = if form.contains_key("verify") {
        Verify::Yes
    } else {
        Verify::No
    };
    match add_credentials(api, &actor, &host, &username, &password, verify) {
        Ok(host) => back(Some(&format!("Saved credentials for {host}.")), None),
        Err(message) => back(None, Some(&message)),
    }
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
    let auth_guard = api
        .registry_auth_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = auth_path(api);
    let mut file = crate::runtime::registry_auth::load(&path).map_err(|e| e.to_string())?;
    for key in auth_keys(&host) {
        file.insert(&key, auth.clone());
    }
    crate::runtime::registry_auth::store(&path, &file).map_err(|e| e.to_string())?;
    drop(auth_guard);
    crate::registry::clear_cache();
    audit_record(api, &actor.account.username, "added registry", &host, None);
    Ok(host)
}

pub(crate) fn remove(api: &Api, request: &Request) -> Response {
    let actor = match require_page_csrf(api, request, Role::Owner) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let host = request.form("host").unwrap_or_default();
    match remove_credentials(api, &actor, &host) {
        Ok(host) => back(Some(&format!("Removed credentials for {host}.")), None),
        Err(message) => back(None, Some(&message)),
    }
}

pub fn remove_credentials(api: &Api, actor: &Session, raw_host: &str) -> Result<String, String> {
    let host = raw_host.trim().to_lowercase();
    let auth_guard = api
        .registry_auth_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
    drop(auth_guard);
    crate::registry::clear_cache();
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

pub fn probe(
    host: &str,
    auth: &str,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
) -> Result<(), String> {
    let api = api_host(host);
    let url = format!("https://{api}/v2/");
    let response = fetch(FetchRequest {
        url: url.clone(),
        headers: vec![("Authorization".to_string(), format!("Basic {auth}"))],
    })?;
    match response.status {
        200 => Ok(()),
        401 => {
            let challenge = response.header("www-authenticate").unwrap_or_default();
            if let Some(params) = crate::registry::resolve::parse_challenge(challenge) {
                return probe_bearer(&url, &params, auth, fetch);
            }
            Err("the registry rejected that username or password".to_string())
        }
        status => Err(format!(
            "the registry answered HTTP {status}; uncheck verify to store anyway"
        )),
    }
}

fn probe_bearer(
    url: &str,
    params: &crate::registry::resolve::Challenge,
    auth: &str,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
) -> Result<(), String> {
    use std::fmt::Write as _;
    if !params.realm.starts_with("https://") {
        return Err("the registry returned an insecure auth realm".to_string());
    }
    let mut token_url = params.realm.clone();
    if !params.service.is_empty() || !params.scope.is_empty() {
        token_url.push(if token_url.contains('?') { '&' } else { '?' });
        if !params.service.is_empty() {
            let _ = write!(token_url, "service={}", params.service);
            if !params.scope.is_empty() {
                token_url.push('&');
            }
        }
        if !params.scope.is_empty() {
            let _ = write!(token_url, "scope={}", params.scope);
        }
    }
    let token_response = fetch(FetchRequest {
        url: token_url,
        headers: vec![("Authorization".to_string(), format!("Basic {auth}"))],
    })?;
    if token_response.status == 401 || token_response.status == 403 {
        return Err("the registry rejected that username or password".to_string());
    }
    if token_response.status != 200 {
        return Err(format!(
            "the registry auth endpoint answered HTTP {}; uncheck verify to store anyway",
            token_response.status
        ));
    }
    let token = crate::registry::resolve::token_from_body(&token_response.body)
        .ok_or_else(|| "the registry token reply was unreadable".to_string())?;
    let authed = fetch(FetchRequest {
        url: url.to_string(),
        headers: vec![("Authorization".to_string(), format!("Bearer {token}"))],
    })?;
    match authed.status {
        200 => Ok(()),
        401 | 403 => Err("the registry rejected that username or password".to_string()),
        status => Err(format!(
            "the registry answered HTTP {status}; uncheck verify to store anyway"
        )),
    }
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
