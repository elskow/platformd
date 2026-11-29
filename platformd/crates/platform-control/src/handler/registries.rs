use crate::context::Api;
use crate::context::Session;
use crate::handler::apps::audit_record;
use crate::handler::{nav_for, owner, owner_csrf};
use crate::registry::{api_host, auth_keys, real_fetch, FetchRequest, FetchResponse};
use crate::transport::{Request, Response};
use askama::Template;
use std::path::PathBuf;

fn auth_path(api: &Api) -> PathBuf {
    api.home.join(&api.config.paths.registry_auth)
}

pub fn page(api: &Api, request: &Request) -> Response {
    let actor = crate::session!(owner(api, request));
    render(api, &actor, None, None)
}

pub fn add(api: &Api, request: &Request) -> Response {
    let actor = crate::session!(owner_csrf(api, request));
    let host = request
        .form("host")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let username = request
        .form("username")
        .unwrap_or_default()
        .trim()
        .to_string();
    let password = request.form("password").unwrap_or_default();
    if host.is_empty() || username.is_empty() || password.is_empty() {
        return render(
            api,
            &actor,
            None,
            Some("host, username, and password are all required".to_string()),
        );
    }
    if !valid_host(&host) {
        return render(
            api,
            &actor,
            None,
            Some(format!("{host:?} is not a registry host")),
        );
    }
    let auth = platform_runtime::registry_auth::basic_auth(&username, &password);
    if request.form("verify").is_some() {
        if let Err(message) = probe(&host, &auth, &real_fetch) {
            return render(api, &actor, None, Some(message));
        }
    }
    let path = auth_path(api);
    let mut file = match platform_runtime::registry_auth::load(&path) {
        Ok(file) => file,
        Err(e) => return render(api, &actor, None, Some(e.to_string())),
    };
    for key in auth_keys(&host) {
        file.insert(&key, auth.clone());
    }
    if let Err(e) = platform_runtime::registry_auth::store(&path, &file) {
        return render(api, &actor, None, Some(e.to_string()));
    }
    audit_record(api, &actor.account.username, "added registry", &host, None);
    render(
        api,
        &actor,
        Some(format!("Saved credentials for {host}.")),
        None,
    )
}

pub fn remove(api: &Api, request: &Request) -> Response {
    let actor = crate::session!(owner_csrf(api, request));
    let host = request
        .form("host")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let path = auth_path(api);
    let mut file = match platform_runtime::registry_auth::load(&path) {
        Ok(file) => file,
        Err(e) => return render(api, &actor, None, Some(e.to_string())),
    };
    let mut removed = false;
    for key in auth_keys(&host) {
        removed |= file.remove(&key);
    }
    if !removed {
        return render(
            api,
            &actor,
            None,
            Some(format!("No credentials stored for {host}.")),
        );
    }
    if let Err(e) = platform_runtime::registry_auth::store(&path, &file) {
        return render(api, &actor, None, Some(e.to_string()));
    }
    audit_record(
        api,
        &actor.account.username,
        "removed registry",
        &host,
        None,
    );
    render(
        api,
        &actor,
        Some(format!("Removed credentials for {host}.")),
        None,
    )
}

fn render(api: &Api, actor: &Session, notice: Option<String>, error: Option<String>) -> Response {
    let (hosts, load_error) = match platform_runtime::registry_auth::load(&auth_path(api)) {
        Ok(file) => (file.hosts().iter().map(ToString::to_string).collect(), None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    let page = crate::views::registries::build(
        nav_for(actor, "registries"),
        hosts,
        notice,
        error.or(load_error),
    );
    match page.render() {
        Ok(html) => Response::html(html),
        Err(e) => Response::server_error(e),
    }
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
