use std::collections::HashMap;
use std::io::Read as _;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

pub mod resolve;

const TIMEOUT: Duration = Duration::from_secs(10);
const CACHE_TTL: Duration = Duration::from_secs(3600);
const CACHE_CAP: usize = 256;
const BODY_CAP: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct FetchRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FetchResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl FetchResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImageRef {
    pub host: String,
    pub repo: String,
    pub tag: String,
    pub original: String,
}

pub(crate) fn is_pinned(input: &str) -> bool {
    input
        .split_once('@')
        .is_some_and(|(_, rest)| rest.starts_with("sha256:") && rest.len() > "sha256:".len())
}

pub(crate) fn parse_ref(raw: &str) -> Result<ImageRef, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("enter an image like redis:7".to_string());
    }
    if raw.contains('@') {
        return Err("that image is already pinned".to_string());
    }
    if raw.contains(char::is_whitespace) || raw.contains("://") {
        return Err(format!("{raw:?} is not an image reference"));
    }
    let (host, remainder) = match raw.split_once('/') {
        Some((first, rest))
            if first.contains('.') || first.contains(':') || first == "localhost" =>
        {
            (first.to_string(), rest)
        }
        _ => ("docker.io".to_string(), raw),
    };
    if host == "localhost"
        || host.starts_with("localhost:")
        || host.starts_with("127.")
        || host == "::1"
        || host.starts_with("[::1]")
    {
        return Err(
            "local images can't be resolved; paste the digest from `podman images --digests`"
                .to_string(),
        );
    }
    let (repo, tag) = match remainder.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => (repo, tag),
        _ => (remainder, "latest"),
    };
    let mut repo = repo.to_string();
    if host == "docker.io" && !repo.contains('/') {
        repo = format!("library/{repo}");
    }
    if repo.is_empty()
        || tag.is_empty()
        || repo.chars().any(|c| {
            !(c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-' | '/'))
        })
        || tag
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
    {
        return Err(format!("{raw:?} is not an image reference"));
    }
    Ok(ImageRef {
        host,
        repo,
        tag: tag.to_string(),
        original: raw.to_string(),
    })
}

pub(crate) fn api_host(host: &str) -> &str {
    if host == "docker.io" {
        "registry-1.docker.io"
    } else {
        host
    }
}

pub(crate) fn auth_keys(host: &str) -> Vec<String> {
    let host = host.trim().to_lowercase();
    let api = api_host(&host).to_string();
    if api == host {
        vec![host]
    } else {
        vec![host, api]
    }
}

pub(crate) fn real_fetch(request: FetchRequest) -> Result<FetchResponse, String> {
    let FetchRequest { url, headers } = request;
    let host = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .ok_or_else(|| "refusing non-https registry url".to_string())?;
    let bare = host.rsplit_once(':').map_or(host, |(name, _)| name);
    let resolved = std::net::ToSocketAddrs::to_socket_addrs(&(bare, 443))
        .map_err(|e| format!("cannot resolve {bare}: {e}"))?;
    for addr in resolved {
        let ip = addr.ip();
        let link = match ip {
            std::net::IpAddr::V4(ip) => {
                ip.is_loopback()
                    || ip.is_private()
                    || ip.is_link_local()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_broadcast()
                    || ip.is_documentation()
            }
            std::net::IpAddr::V6(ip) => {
                ip.is_loopback() || ip.is_unique_local() || ip.is_unspecified() || ip.is_multicast()
            }
        };
        if link {
            return Err(format!("refusing non-public registry host {bare}"));
        }
    }
    let agent = ureq::AgentBuilder::new().timeout(TIMEOUT).build();
    let mut call = agent.get(&url);
    for (name, value) in &headers {
        call = call.set(name, value);
    }
    let (status, response) = match call.call() {
        Ok(response) => (response.status(), response),
        Err(ureq::Error::Status(code, response)) => (code, response),
        Err(error) => return Err(error.to_string()),
    };
    let landed = response
        .get_url()
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .map_or_default(|host| host.rsplit_once(':').map_or(host, |(name, _)| name));
    if landed != bare {
        return Err(format!(
            "registry redirected unexpectedly ({landed} != {bare})"
        ));
    }
    let mut headers = Vec::new();
    for name in response.headers_names() {
        if let Some(value) = response.header(&name) {
            headers.push((name, value.to_string()));
        }
    }
    let mut body = String::new();
    response
        .into_reader()
        .take(BODY_CAP)
        .read_to_string(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(FetchResponse {
        status,
        headers,
        body,
    })
}

static CACHE: LazyLock<Mutex<HashMap<String, (String, Instant)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn cache_get(key: &str) -> Option<String> {
    let guard = CACHE.lock().ok()?;
    let (pinned, at) = guard.get(key)?;
    (*at + CACHE_TTL > Instant::now()).then(|| pinned.clone())
}

pub(crate) fn cache_put(key: &str, pinned: &str) {
    let Ok(mut guard) = CACHE.lock() else {
        return;
    };
    if guard.len() >= CACHE_CAP {
        guard.retain(|_, (_, at)| *at + CACHE_TTL > Instant::now());
    }
    if guard.len() >= CACHE_CAP {
        guard.clear();
    }
    guard.insert(key.to_string(), (pinned.to_string(), Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_names_gain_library_and_latest() {
        let parsed = parse_ref("redis").expect("parse");
        assert_eq!(parsed.host, "docker.io");
        assert_eq!(parsed.repo, "library/redis");
        assert_eq!(parsed.tag, "latest");
        let parsed = parse_ref("docker.io/library/redis:7").expect("parse");
        assert_eq!(parsed.repo, "library/redis");
        assert_eq!(parsed.tag, "7");
    }

    #[test]
    fn registries_keep_their_host_and_repo() {
        let parsed = parse_ref("ghcr.io/owner/app:1").expect("parse");
        assert_eq!(parsed.host, "ghcr.io");
        assert_eq!(parsed.repo, "owner/app");
        assert_eq!(parsed.tag, "1");
    }

    #[test]
    fn local_and_sloppy_refs_are_rejected() {
        assert!(parse_ref("").is_err());
        assert!(parse_ref("Redis:7").is_err());
        assert!(parse_ref("not an image").is_err());
        assert!(parse_ref("localhost:5000/app:1").is_err());
        assert!(parse_ref("redis@sha256:abc").is_err());
    }

    #[test]
    fn api_host_maps_docker_hub() {
        assert_eq!(api_host("docker.io"), "registry-1.docker.io");
        assert_eq!(api_host("ghcr.io"), "ghcr.io");
    }
}
