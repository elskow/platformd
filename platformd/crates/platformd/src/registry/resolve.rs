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
            ResolveError::InvalidRef(detail) | ResolveError::NotFound(detail) => {
                write!(f, "{detail}")
            }
            ResolveError::NeedsLogin(host) => {
                write!(f, "{host} needs a login; save credentials on the Registries page or paste the full digest instead")
            }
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
    let pinned = resolve_with(input, basic, &real_fetch)?;
    cache_put(input, &pinned);
    Ok(pinned)
}

pub fn resolve_fresh(input: &str, basic: Option<&str>) -> Result<String, ResolveError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ResolveError::InvalidRef(
            "enter an image like redis:7".to_string(),
        ));
    }
    if is_pinned(input) {
        return Ok(input.to_string());
    }
    resolve_with(input, basic, &real_fetch)
}

pub fn host_of(input: &str) -> Option<String> {
    parse_ref(input.trim()).map(|reference| reference.host).ok()
}

pub fn resolve_with(
    input: &str,
    basic: Option<&str>,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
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
            .map(|digest| {
                format!(
                    "{}/{}:{}@{}",
                    reference.host, reference.repo, reference.tag, digest
                )
            })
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
                .map(|digest| {
                    format!(
                        "{}/{}:{}@{}",
                        reference.host, reference.repo, reference.tag, digest
                    )
                })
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

pub(crate) struct Challenge {
    pub(crate) realm: String,
    pub(crate) service: String,
    pub(crate) scope: String,
}

pub(crate) fn parse_challenge(header: &str) -> Option<Challenge> {
    let params = header
        .split_once(' ')
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, rest)| rest)?;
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
    use std::fmt::Write as _;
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
        let _ = write!(url, "service={}&", params.service);
    }
    let _ = write!(url, "scope={scope}");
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

pub(crate) fn token_from_body(body: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(body).ok()?;
    parsed
        .get("token")
        .or_else(|| parsed.get("access_token"))?
        .as_str()
        .map(str::to_string)
}
