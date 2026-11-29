use crate::registry::{api_host, cache_get, cache_put, is_pinned, parse_ref, real_fetch, ImageRef};
pub use crate::registry::{FetchRequest, FetchResponse};

const ACCEPT: &str = "application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.v2+json, application/vnd.oci.image.manifest.v1+json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    InvalidRef(String),
    NeedsLogin(String),
    NotFound(String),
    Network(String),
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::InvalidRef(detail) => write!(f, "{detail}"),
            ResolveError::NeedsLogin(host) => {
                write!(f, "{host} needs a login; save credentials on the Registries page or paste the full digest instead")
            }
            ResolveError::NotFound(detail) => write!(f, "{detail}"),
            ResolveError::Network(detail) => {
                write!(
                    f,
                    "couldn't reach the registry ({detail}); paste the full digest instead"
                )
            }
        }
    }
}

impl std::error::Error for ResolveError {}

pub fn resolve(input: &str) -> Result<String, ResolveError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ResolveError::InvalidRef(
            "enter an image like redis:7".to_string(),
        ));
    }
    if is_pinned(input) {
        return Ok(input.to_string());
    }
    if let Some(hit) = cache_get(input) {
        return Ok(hit);
    }
    let pinned = resolve_with(input, &real_fetch)?;
    cache_put(input, &pinned);
    Ok(pinned)
}

pub fn resolve_auth(input: &str, basic: Option<&str>) -> Result<String, ResolveError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ResolveError::InvalidRef(
            "enter an image like redis:7".to_string(),
        ));
    }
    if is_pinned(input) {
        return Ok(input.to_string());
    }
    if let Some(hit) = cache_get(input) {
        return Ok(hit);
    }
    let pinned = resolve_inner(input, &real_fetch, basic)?;
    cache_put(input, &pinned);
    Ok(pinned)
}

pub fn host_of(input: &str) -> Option<String> {
    parse_ref(input.trim()).map(|reference| reference.host).ok()
}

pub fn resolve_with(
    input: &str,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
) -> Result<String, ResolveError> {
    resolve_inner(input, fetch, None)
}

fn resolve_inner(
    input: &str,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
    basic: Option<&str>,
) -> Result<String, ResolveError> {
    let reference = parse_ref(input).map_err(ResolveError::InvalidRef)?;
    let manifest_url = format!(
        "https://{}/v2/{}/manifests/{}",
        api_host(&reference.host),
        reference.repo,
        reference.tag
    );
    let attempt = |token: Option<&str>| {
        let mut headers = vec![("Accept".to_string(), ACCEPT.to_string())];
        if let Some(token) = token {
            headers.push(("Authorization".to_string(), format!("Bearer {token}")));
        }
        fetch(FetchRequest {
            url: manifest_url.clone(),
            headers,
        })
    };
    let response = attempt(None).map_err(ResolveError::Network)?;
    if response.status == 200 {
        return digest_of(&response)
            .map(|digest| format!("{}@{}", reference.original, digest))
            .ok_or_else(|| {
                ResolveError::Network("registry answered without a digest".to_string())
            });
    }
    if response.status == 401 {
        let challenge = response.header("www-authenticate").unwrap_or_default();
        let token = bearer_token(challenge, &reference, fetch, basic)?;
        let authed = attempt(Some(&token)).map_err(ResolveError::Network)?;
        if authed.status == 200 {
            return digest_of(&authed)
                .map(|digest| format!("{}@{}", reference.original, digest))
                .ok_or_else(|| {
                    ResolveError::Network("registry answered without a digest".to_string())
                });
        }
        return Err(manifest_error(&authed, &reference));
    }
    Err(manifest_error(&response, &reference))
}

fn digest_of(response: &FetchResponse) -> Option<String> {
    response
        .header("docker-content-digest")
        .filter(|digest| digest.starts_with("sha256:"))
        .map(str::to_string)
}

fn manifest_error(response: &FetchResponse, reference: &ImageRef) -> ResolveError {
    if response.status == 401 || response.status == 403 {
        return ResolveError::NeedsLogin(reference.host.clone());
    }
    if let Some(code) = oci_code(&response.body) {
        match code.as_str() {
            "MANIFEST_UNKNOWN" => {
                return ResolveError::NotFound(format!(
                    "tag {:?} not found on {}",
                    reference.tag, reference.host
                ));
            }
            "NAME_UNKNOWN" => {
                return ResolveError::NotFound(format!(
                    "repository {:?} not found on {}",
                    reference.repo, reference.host
                ));
            }
            "UNAUTHORIZED" | "DENIED" => {
                return ResolveError::NeedsLogin(reference.host.clone());
            }
            _ => {}
        }
    }
    if response.status == 404 {
        return ResolveError::NotFound(format!(
            "{:?} not found on {}",
            reference.original, reference.host
        ));
    }
    ResolveError::Network(format!("registry answered {}", response.status))
}

fn oci_code(body: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(body).ok()?;
    parsed
        .get("errors")?
        .get(0)?
        .get("code")?
        .as_str()
        .map(str::to_string)
}

struct Challenge {
    realm: String,
    service: String,
    scope: String,
}

fn parse_challenge(header: &str) -> Option<Challenge> {
    let params = header.strip_prefix("Bearer ")?;
    let mut realm = None;
    let mut service = String::new();
    let mut scope = String::new();
    for part in params.split(',') {
        let (key, quoted) = part.split_once('=')?;
        let value = quoted.trim().trim_matches('"');
        match key.trim() {
            "realm" => realm = Some(value.to_string()),
            "service" => service = value.to_string(),
            "scope" => scope = value.to_string(),
            _ => {}
        }
    }
    Some(Challenge {
        realm: realm?,
        service,
        scope,
    })
}

fn bearer_token(
    challenge: &str,
    reference: &ImageRef,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
    basic: Option<&str>,
) -> Result<String, ResolveError> {
    let params = parse_challenge(challenge)
        .ok_or_else(|| ResolveError::NeedsLogin(reference.host.clone()))?;
    if !params.realm.starts_with("https://") {
        return Err(ResolveError::NeedsLogin(reference.host.clone()));
    }
    let scope = if params.scope.is_empty() {
        format!("repository:{}:pull", reference.repo)
    } else {
        params.scope
    };
    let mut url = params.realm;
    url.push(if url.contains('?') { '&' } else { '?' });
    if !params.service.is_empty() {
        url.push_str(&format!("service={}&", params.service));
    }
    url.push_str(&format!("scope={scope}"));
    let mut headers = Vec::new();
    if let Some(basic) = basic {
        headers.push(("Authorization".to_string(), format!("Basic {basic}")));
    }
    let response = fetch(FetchRequest { url, headers }).map_err(ResolveError::Network)?;
    if response.status != 200 {
        return Err(ResolveError::NeedsLogin(reference.host.clone()));
    }
    token_from_body(&response.body)
        .ok_or_else(|| ResolveError::Network("registry token reply was unreadable".to_string()))
}

fn token_from_body(body: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(body).ok()?;
    parsed
        .get("token")
        .or_else(|| parsed.get("access_token"))?
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetched<'a>(
        calls: &'a std::cell::RefCell<Vec<FetchRequest>>,
        status: u16,
        headers: Vec<(&'a str, &'a str)>,
        body: &'a str,
    ) -> impl Fn(FetchRequest) -> Result<FetchResponse, String> + 'a {
        move |request: FetchRequest| {
            calls.borrow_mut().push(request.clone());
            Ok(FetchResponse {
                status,
                headers: headers
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                body: body.to_string(),
            })
        }
    }

    #[test]
    fn pinned_input_passes_through_untouched() {
        let pinned =
            "redis:7@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
        assert_eq!(resolve(pinned).unwrap(), pinned);
    }

    #[test]
    fn direct_manifest_yields_a_pinned_ref() {
        let calls = std::cell::RefCell::new(Vec::new());
        let fetch = fetched(
            &calls,
            200,
            vec![("Docker-Content-Digest", "sha256:abc123")],
            "{}",
        );
        let pinned = resolve_with("redis:7", &fetch).unwrap();
        assert_eq!(pinned, "redis:7@sha256:abc123");
        assert_eq!(calls.borrow().len(), 1);
        assert_eq!(
            calls.borrow()[0].url,
            "https://registry-1.docker.io/v2/library/redis/manifests/7"
        );
    }

    #[test]
    fn bearer_challenge_fetches_a_token_and_retries() {
        let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
        let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
            seen.borrow_mut().push(request.url.clone());
            if request.url.contains("/token") {
                return Ok(FetchResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: r#"{"token":"tok"}"#.to_string(),
                });
            }
            if request.headers.iter().any(|(_, v)| v == "Bearer tok") {
                return Ok(FetchResponse {
                    status: 200,
                    headers: vec![(
                        "Docker-Content-Digest".to_string(),
                        "sha256:def456".to_string(),
                    )],
                    body: "{}".to_string(),
                });
            }
            Ok(FetchResponse {
                status: 401,
                headers: vec![(
                    "WWW-Authenticate".to_string(),
                    "Bearer realm=\"https://auth.example/token\",service=\"registry\",scope=\"repository:library/redis:pull\"".to_string(),
                )],
                body: "{}".to_string(),
            })
        };
        let pinned = resolve_with("redis:7", &fetch).unwrap();
        assert_eq!(pinned, "redis:7@sha256:def456");
        assert_eq!(seen.borrow().len(), 3);
    }

    #[test]
    fn stored_credentials_ride_the_token_request() {
        let seen: std::cell::RefCell<Vec<FetchRequest>> = std::cell::RefCell::new(Vec::new());
        let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
            seen.borrow_mut().push(request.clone());
            if request.url.contains("/token") {
                return Ok(FetchResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: r#"{"token":"tok"}"#.to_string(),
                });
            }
            if request.headers.iter().any(|(_, v)| v == "Bearer tok") {
                return Ok(FetchResponse {
                    status: 200,
                    headers: vec![(
                        "Docker-Content-Digest".to_string(),
                        "sha256:def456".to_string(),
                    )],
                    body: "{}".to_string(),
                });
            }
            Ok(FetchResponse {
                status: 401,
                headers: vec![(
                    "WWW-Authenticate".to_string(),
                    "Bearer realm=\"https://auth.example/token\",service=\"registry\",scope=\"repository:library/redis:pull\"".to_string(),
                )],
                body: "{}".to_string(),
            })
        };
        let pinned = resolve_inner("redis:7", &fetch, Some("dXNlcjpwYXNz")).unwrap();
        assert_eq!(pinned, "redis:7@sha256:def456");
        let token_call = seen
            .borrow()
            .iter()
            .find(|call| call.url.contains("/token"))
            .expect("token fetch")
            .clone();
        assert!(token_call
            .headers
            .iter()
            .any(|(name, value)| { name == "Authorization" && value == "Basic dXNlcjpwYXNz" }));
    }

    #[test]
    fn host_of_maps_bare_refs_to_docker_io() {
        assert_eq!(host_of("redis:7"), Some("docker.io".to_string()));
        assert_eq!(host_of("ghcr.io/a/b:1"), Some("ghcr.io".to_string()));
        assert_eq!(host_of(":::nope"), None);
    }

    #[test]
    fn unknown_tag_names_the_tag() {
        let calls = std::cell::RefCell::new(Vec::new());
        let fetch = fetched(
            &calls,
            404,
            Vec::new(),
            r#"{"errors":[{"code":"MANIFEST_UNKNOWN","message":"nope"}]}"#,
        );
        let error = resolve_with("redis:nope", &fetch).expect_err("unknown tag");
        assert_eq!(error.to_string(), "tag \"nope\" not found on docker.io");
    }

    #[test]
    fn basic_challenge_means_login() {
        let calls = std::cell::RefCell::new(Vec::new());
        let fetch = fetched(
            &calls,
            401,
            vec![("WWW-Authenticate", "Basic realm=\"x\"")],
            "{}",
        );
        let error = resolve_with("quay.io/a/b:1", &fetch).expect_err("basic auth");
        assert!(matches!(error, ResolveError::NeedsLogin(_)));
    }

    #[test]
    fn non_https_token_realm_is_rejected() {
        let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
        let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
            seen.borrow_mut().push(request.url.clone());
            Ok(FetchResponse {
                status: 401,
                headers: vec![(
                    "WWW-Authenticate".to_string(),
                    "Bearer realm=\"http://evil/token\"".to_string(),
                )],
                body: "{}".to_string(),
            })
        };
        let error = resolve_with("redis:7", &fetch).expect_err("http realm");
        assert!(matches!(error, ResolveError::NeedsLogin(_)));
        assert_eq!(seen.borrow().len(), 1);
    }

    #[test]
    #[ignore]
    fn live_docker_hub_resolves() {
        let pinned = resolve("library/hello-world:latest").expect("live resolve");
        assert!(pinned.starts_with("library/hello-world:latest@sha256:"));
    }
}
