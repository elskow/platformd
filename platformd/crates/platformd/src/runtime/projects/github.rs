use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

const DEFAULT_API_BASE: &str = "https://api.github.com";
const TIMEOUT: Duration = Duration::from_secs(10);
const BODY_CAP: u64 = 1 << 20;
const MAX_PAGES: usize = 20;
const TOKEN_TTL_SECS: u64 = 3300;
const ACCEPT: &str = "application/vnd.github+json";
const API_VERSION: &str = "2022-11-28";
const USER_AGENT: &str = "platformd";

type TokenCache = BTreeMap<u64, (String, u64)>;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GithubSettings {
    pub app_id: u64,
    pub slug: String,
    pub private_key_pem: String,
    #[serde(default)]
    pub installation_id: Option<u64>,
    #[serde(default)]
    pub webhook_secret: Option<String>,
}

impl std::fmt::Debug for GithubSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GithubSettings")
            .field("app_id", &self.app_id)
            .field("slug", &self.slug)
            .field("private_key_pem", &"<redacted>")
            .field("installation_id", &self.installation_id)
            .field(
                "webhook_secret",
                &self.webhook_secret.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub id: u64,
    pub account: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub full_name: String,
    pub default_branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GithubError {
    #[error("GitHub is not configured yet")]
    NotConfigured,
    #[error("GitHub rejected the app credentials")]
    Unauthorized,
    #[error("GitHub did not find that resource")]
    NotFound,
    #[error("GitHub request failed: {0}")]
    Http(String),
    #[error("GitHub returned invalid JSON: {0}")]
    Json(String),
}

pub struct Github {
    api_base: String,
    agent: ureq::Agent,
    tokens: Mutex<TokenCache>,
}

impl std::fmt::Debug for Github {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Github")
            .field("api_base", &self.api_base)
            .field("agent", &"<ureq agent>")
            .field("tokens", &"<redacted>")
            .finish()
    }
}

impl Default for Github {
    fn default() -> Self {
        Self::new()
    }
}

impl Github {
    pub fn new() -> Self {
        let base =
            std::env::var("PLATFORMD_GITHUB_API").unwrap_or_else(|_| DEFAULT_API_BASE.to_string());
        Self::with_api_base(base)
    }

    pub fn with_api_base(base: impl Into<String>) -> Self {
        let api_base = base.into().trim_end_matches('/').to_string();
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        Github {
            api_base,
            agent,
            tokens: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn load(path: &Path) -> Result<Option<GithubSettings>, String> {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|error| format!("{}: {error}", path.display())),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(format!("{}: {source}", path.display())),
        }
    }

    pub fn save(path: &Path, settings: &GithubSettings) -> Result<(), String> {
        let raw = serde_json::to_string_pretty(settings)
            .map_err(|error| format!("github settings: {error}"))?;
        crate::auth::private_file::write_private(path, &raw)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn install_url(settings: &GithubSettings) -> String {
        format!(
            "https://github.com/apps/{}/installations/new",
            settings.slug
        )
    }

    pub fn installations(
        &self,
        settings: &GithubSettings,
    ) -> Result<Vec<Installation>, GithubError> {
        let jwt = Self::app_jwt(settings)?;
        let rows: Vec<ApiInstallation> = self.get("/app/installations", &bearer(&jwt))?;
        Ok(rows
            .into_iter()
            .map(|row| Installation {
                id: row.id,
                account: row.account.login,
            })
            .collect())
    }

    pub fn clear_tokens(&self) {
        if let Ok(mut cache) = self.tokens.lock() {
            cache.clear();
        }
    }

    pub fn repos(
        &self,
        settings: &GithubSettings,
        installation_id: u64,
    ) -> Result<Vec<Repo>, GithubError> {
        let token = self.token(settings, installation_id)?;
        let authorization = bearer(&token);
        let mut next = Some(format!(
            "{}/installation/repositories?per_page=100",
            self.api_base
        ));
        let mut repos = Vec::new();
        let mut pages = 0;
        while let Some(url) = next.take() {
            if pages >= MAX_PAGES {
                break;
            }
            let (list, next_url): (ApiRepositories, Option<String>) =
                self.get_url_paged(&url, &authorization)?;
            repos.extend(list.repositories.into_iter().map(|row| Repo {
                full_name: row.full_name,
                default_branch: row.default_branch,
            }));
            next = next_url;
            pages += 1;
        }
        Ok(repos)
    }

    pub fn branches(
        &self,
        settings: &GithubSettings,
        installation_id: u64,
        repo: &str,
    ) -> Result<Vec<String>, GithubError> {
        let token = self.token(settings, installation_id)?;
        let authorization = bearer(&token);
        let mut next = Some(format!(
            "{}/repos/{repo}/branches?per_page=100",
            self.api_base
        ));
        let mut branches = Vec::new();
        let mut pages = 0;
        while let Some(url) = next.take() {
            if pages >= MAX_PAGES {
                break;
            }
            let (rows, next_url): (Vec<ApiBranch>, Option<String>) =
                self.get_url_paged(&url, &authorization)?;
            branches.extend(rows.into_iter().map(|row| row.name));
            next = next_url;
            pages += 1;
        }
        Ok(branches)
    }

    pub fn resolve_branch(
        &self,
        settings: &GithubSettings,
        installation_id: u64,
        repo: &str,
        branch: &str,
    ) -> Result<String, GithubError> {
        let token = self.token(settings, installation_id)?;
        let detail: ApiBranchDetail = self.get(
            &format!("/repos/{repo}/branches/{}", branch_path(branch)),
            &bearer(&token),
        )?;
        Ok(detail.commit.sha)
    }

    pub fn token(
        &self,
        settings: &GithubSettings,
        installation_id: u64,
    ) -> Result<String, GithubError> {
        let now = crate::unix_now();
        {
            let cache = self.lock_tokens()?;
            if let Some((token, expires)) = cache.get(&installation_id) {
                if *expires > now {
                    return Ok(token.clone());
                }
            }
        }
        let jwt = Self::app_jwt(settings)?;
        let response: ApiToken = self.post(
            &format!("/app/installations/{installation_id}/access_tokens"),
            &bearer(&jwt),
        )?;
        let expires = now.saturating_add(TOKEN_TTL_SECS);
        self.lock_tokens()?
            .insert(installation_id, (response.token.clone(), expires));
        Ok(response.token)
    }

    fn lock_tokens(&self) -> Result<std::sync::MutexGuard<'_, TokenCache>, GithubError> {
        self.tokens
            .lock()
            .map_err(|_| GithubError::Http("token cache poisoned".to_string()))
    }

    fn app_jwt(settings: &GithubSettings) -> Result<String, GithubError> {
        #[derive(Serialize)]
        struct Claims {
            iss: u64,
            iat: u64,
            exp: u64,
        }
        let now = crate::unix_now();
        let claims = Claims {
            iss: settings.app_id,
            iat: now.saturating_sub(60),
            exp: now.saturating_add(600),
        };
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(settings.private_key_pem.as_bytes())
            .map_err(|error| {
                GithubError::Http(format!("invalid GitHub App private key: {error}"))
            })?;
        let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
        jsonwebtoken::encode(&header, &claims, &key)
            .map_err(|error| GithubError::Http(error.to_string()))
    }

    fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        authorization: &str,
    ) -> Result<T, GithubError> {
        let url = format!("{}{path}", self.api_base);
        let response = check_response(with_headers(self.agent.get(&url), authorization).call())?;
        json(response)
    }

    fn get_url_paged<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
        authorization: &str,
    ) -> Result<(T, Option<String>), GithubError> {
        let response = check_response(with_headers(self.agent.get(url), authorization).call())?;
        let next = response
            .headers()
            .get("link")
            .and_then(|value| value.to_str().ok())
            .and_then(|header| parse_next_link(header, &self.api_base));
        let value = json(response)?;
        Ok((value, next))
    }

    fn post<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        authorization: &str,
    ) -> Result<T, GithubError> {
        let url = format!("{}{path}", self.api_base);
        let response =
            check_response(with_headers(self.agent.post(&url), authorization).send_empty())?;
        json(response)
    }
}

fn with_headers<B>(call: ureq::RequestBuilder<B>, authorization: &str) -> ureq::RequestBuilder<B> {
    call.header("Accept", ACCEPT)
        .header("X-GitHub-Api-Version", API_VERSION)
        .header("User-Agent", USER_AGENT)
        .header("Authorization", authorization)
}

fn check_response(
    result: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<ureq::http::Response<ureq::Body>, GithubError> {
    let response = result.map_err(|error| GithubError::Http(error.to_string()))?;
    let status = response.status().as_u16();
    if !(200..=299).contains(&status) {
        return Err(status_error(status));
    }
    Ok(response)
}

fn json<T: serde::de::DeserializeOwned>(
    mut response: ureq::http::Response<ureq::Body>,
) -> Result<T, GithubError> {
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(BODY_CAP)
        .read_to_string(&mut body)
        .map_err(|error| GithubError::Http(error.to_string()))?;
    serde_json::from_str(&body).map_err(|error| GithubError::Json(error.to_string()))
}

fn status_error(status: u16) -> GithubError {
    match status {
        401 | 403 => GithubError::Unauthorized,
        404 => GithubError::NotFound,
        _ => GithubError::Http(format!("status {status}")),
    }
}

fn parse_next_link(header: &str, api_base: &str) -> Option<String> {
    for part in header.split(',') {
        let mut segments = part.split(';');
        let url_part = segments.next()?.trim();
        let is_next = segments.any(|segment| {
            let trimmed = segment.trim();
            trimmed == "rel=\"next\"" || trimmed == "rel=next"
        });
        if !is_next {
            continue;
        }
        let url = url_part.strip_prefix('<')?.strip_suffix('>')?.trim();
        if url.starts_with(api_base)
            && url
                .as_bytes()
                .get(api_base.len())
                .is_none_or(|byte| matches!(byte, b'/' | b'?'))
        {
            return Some(url.to_string());
        }
    }
    None
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

pub fn branch_path(branch: &str) -> String {
    let mut out = String::with_capacity(branch.len());
    for byte in branch.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0F));
        }
    }
    out
}

fn hex_digit(value: u8) -> char {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    char::from(HEX[usize::from(value)])
}

#[derive(Debug, Deserialize)]
struct ApiInstallation {
    id: u64,
    account: ApiAccount,
}

#[derive(Debug, Deserialize)]
struct ApiAccount {
    login: String,
}

#[derive(Debug, Deserialize)]
struct ApiRepositories {
    repositories: Vec<ApiRepo>,
}

#[derive(Debug, Deserialize)]
struct ApiRepo {
    full_name: String,
    default_branch: String,
}

#[derive(Debug, Deserialize)]
struct ApiBranch {
    name: String,
}

#[derive(Debug, Deserialize)]
struct ApiBranchDetail {
    commit: ApiCommit,
}

#[derive(Debug, Deserialize)]
struct ApiCommit {
    sha: String,
}

#[derive(Debug, Deserialize)]
struct ApiToken {
    token: String,
}

#[cfg(test)]
mod tests {
    use super::branch_path;

    #[test]
    fn branches_escape_everything_but_the_safe_set() {
        assert_eq!(branch_path("feature/x"), "feature%2Fx");
        assert_eq!(branch_path("release-1.2_3"), "release-1.2_3");
        assert_eq!(branch_path("a b"), "a%20b");
        assert_eq!(branch_path("caf\u{e9}"), "caf%C3%A9");
    }
}
