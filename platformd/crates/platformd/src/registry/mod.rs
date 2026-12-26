use std::collections::HashMap;
use std::io::Read as _;
use std::net::IpAddr;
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

pub(crate) fn parse_https_host(url: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "refusing non-https registry url".to_string())?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() {
        return Err("missing registry host".to_string());
    }
    if authority.contains('@') {
        return Err("refusing registry url with userinfo".to_string());
    }
    let host = if let Some(after_open) = authority.strip_prefix('[') {
        let Some((ip, tail)) = after_open.split_once(']') else {
            return Err("invalid IPv6 host in registry url".to_string());
        };
        if !tail.is_empty() {
            let Some(port) = tail.strip_prefix(':') else {
                return Err("invalid port in registry url".to_string());
            };
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err("invalid port in registry url".to_string());
            }
        }
        ip.to_string()
    } else {
        let host = match authority.split_once(':') {
            Some((name, port)) => {
                if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("invalid port in registry url".to_string());
                }
                name
            }
            None => authority,
        };
        host.to_string()
    };
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err("invalid registry host".to_string());
    }
    Ok(host.to_ascii_lowercase())
}

pub(crate) fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let o = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_broadcast()
                || ip.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (o[1] & 0xc0) == 64)
        }
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_non_public_ip(IpAddr::V4(v4));
            }
            let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
            ip.is_loopback()
                || ip.is_unique_local()
                || ip.is_unspecified()
                || ip.is_multicast()
                || link_local
        }
    }
}

#[derive(Debug)]
struct PublicResolver;

impl ureq::unversioned::resolver::Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let addrs = ureq::unversioned::resolver::DefaultResolver::default()
            .resolve(uri, config, timeout)?;
        for addr in &addrs {
            if is_non_public_ip(addr.ip()) {
                return Err(ureq::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("refusing non-public registry address {}", addr.ip()),
                )));
            }
        }
        Ok(addrs)
    }
}

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .build();
    ureq::Agent::with_parts(
        config,
        ureq::unversioned::transport::DefaultConnector::default(),
        PublicResolver,
    )
});

pub(crate) fn real_fetch(request: FetchRequest) -> Result<FetchResponse, String> {
    let FetchRequest { url, headers } = request;
    let bare = parse_https_host(&url)?;
    if let Ok(ip) = bare.parse::<IpAddr>() {
        if is_non_public_ip(ip) {
            return Err(format!("refusing non-public registry host {bare}"));
        }
    }
    let mut call = AGENT.get(&url);
    for (name, value) in &headers {
        call = call.header(name, value);
    }
    let mut response = call.call().map_err(|error| format!("{url}: {error}"))?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        return Err(format!("registry redirected unexpectedly (HTTP {status})"));
    }
    let mut headers = Vec::new();
    for (name, value) in response.headers() {
        if let Ok(value) = value.to_str() {
            headers.push((name.as_str().to_string(), value.to_string()));
        }
    }
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(BODY_CAP)
        .read_to_string(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(FetchResponse {
        status,
        headers,
        body,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    input: String,
    cred_tag: Option<u64>,
    cred_len: usize,
}

impl CacheKey {
    fn new(input: &str, basic: Option<&str>) -> Self {
        let (cred_tag, cred_len) = match basic {
            Some(raw) => {
                // Separate authenticated vs anonymous cache entries and isolate
                // different credentials without retaining raw secrets in keys.
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                for byte in raw.as_bytes() {
                    hash ^= u64::from(*byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
                (Some(hash), raw.len())
            }
            None => (None, 0),
        };
        CacheKey {
            input: input.to_string(),
            cred_tag,
            cred_len,
        }
    }
}

static CACHE: LazyLock<Mutex<HashMap<CacheKey, (String, Instant)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn cache_get(input: &str, basic: Option<&str>) -> Option<String> {
    let key = CacheKey::new(input, basic);
    let guard = CACHE.lock().ok()?;
    let (pinned, at) = guard.get(&key)?;
    (*at + CACHE_TTL > Instant::now()).then(|| pinned.clone())
}

pub(crate) fn cache_put(input: &str, basic: Option<&str>, pinned: &str) {
    let Ok(mut guard) = CACHE.lock() else {
        return;
    };
    if guard.len() >= CACHE_CAP {
        guard.retain(|_, (_, at)| *at + CACHE_TTL > Instant::now());
    }
    if guard.len() >= CACHE_CAP {
        guard.clear();
    }
    let key = CacheKey::new(input, basic);
    guard.insert(key, (pinned.to_string(), Instant::now()));
}

pub fn clear_cache() {
    if let Ok(mut guard) = CACHE.lock() {
        guard.clear();
    }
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

    #[test]
    fn non_public_ips_and_bad_urls_are_rejected() {
        assert!(is_non_public_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(is_non_public_ip("::ffff:169.254.169.254".parse().unwrap()));
        assert!(is_non_public_ip("fe80::1".parse().unwrap()));
        assert!(is_non_public_ip("100.64.0.1".parse().unwrap()));
        assert!(is_non_public_ip("0.1.2.3".parse().unwrap()));
        assert!(!is_non_public_ip("1.1.1.1".parse().unwrap()));
        assert!(parse_https_host("https://public.com@127.0.0.1/").is_err());
        assert!(parse_https_host("http://ghcr.io/v2/").is_err());
        assert_eq!(parse_https_host("https://[::1]:443/v2/").unwrap(), "::1");
        assert_eq!(
            parse_https_host("https://ghcr.io?foo=bar").unwrap(),
            "ghcr.io"
        );
    }
}
