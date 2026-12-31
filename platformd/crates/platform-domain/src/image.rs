use serde::{Deserialize, Deserializer};

const DIGEST_PREFIX: &str = "sha256:";
const DIGEST_HEX_LEN: usize = 64;
pub const LOCAL_PREFIX: &str = "localhost/platformd/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("image {0:?} must be pinned by a sha256 digest or be a local build ref (localhost/platformd/<app>:<64-hex>)")]
pub struct ImageError(pub String);

impl Image {
    pub fn new(raw: impl Into<String>) -> Result<Self, ImageError> {
        let raw = raw.into();
        if let Some(rest) = raw.strip_prefix(LOCAL_PREFIX) {
            let (app, id) = rest
                .split_once(':')
                .ok_or_else(|| ImageError(raw.clone()))?;
            if id.contains(':') || crate::Name::new(app).is_err() || !is_hex64(id) {
                return Err(ImageError(raw));
            }
            return Ok(Image(raw));
        }
        let (repository, digest) = raw
            .rsplit_once('@')
            .ok_or_else(|| ImageError(raw.clone()))?;
        let hex = digest
            .strip_prefix(DIGEST_PREFIX)
            .ok_or_else(|| ImageError(raw.clone()))?;
        if !is_hex64(hex) || !is_valid_repository(repository) {
            return Err(ImageError(raw));
        }
        Ok(Image(raw))
    }

    pub fn local(app: &crate::Name, image_id: &str) -> Result<Self, ImageError> {
        let full = format!("{LOCAL_PREFIX}{app}:{image_id}");
        if !is_hex64(image_id) {
            return Err(ImageError(full));
        }
        Ok(Image(full))
    }

    pub fn is_local(&self) -> bool {
        self.0.starts_with(LOCAL_PREFIX)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn digest(&self) -> &str {
        self.0.rsplit_once('@').map_or("", |(_, digest)| digest)
    }
}

fn is_hex64(raw: &str) -> bool {
    raw.len() == DIGEST_HEX_LEN
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_valid_repository(repo: &str) -> bool {
    if repo.is_empty()
        || repo.starts_with('-')
        || repo.contains('@')
        || repo.contains('%')
        || repo.contains('\\')
        || crate::validation::violation::has_control_chars(repo)
    {
        return false;
    }
    if repo.bytes().any(|b| {
        matches!(
            b,
            b'$' | b'`' | b';' | b'\'' | b'"' | b' ' | b'\t' | b'\n' | b'\r'
        )
    }) {
        return false;
    }
    let (name, tag) = match repo.rsplit_once(':') {
        Some((n, t)) if !t.contains('/') => (n, Some(t)),
        _ => (repo, None),
    };
    if name.is_empty() || name.ends_with('/') {
        return false;
    }
    // Reject Podman transport prefixes like `dir:/etc`, `oci-archive:/tmp/x`.
    if let Some((first, _)) = name.split_once('/') {
        if let Some((scheme, port)) = first.split_once(':') {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) || scheme.is_empty() {
                return false;
            }
        }
    } else if name.contains(':') {
        return false;
    }
    if !name.split('/').all(|seg| {
        !seg.is_empty()
            && !seg.starts_with('-')
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }) {
        return false;
    }
    if let Some(tag) = tag {
        if tag.is_empty()
            || !tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return false;
        }
    }
    true
}

impl<'de> Deserialize<'de> for Image {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Image::new(raw).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pinned(repo: &str) -> String {
        format!("{repo}@sha256:{}", "a".repeat(64))
    }

    #[test]
    fn repository_with_a_newline_is_not_an_image() {
        assert!(Image::new(pinned("r/a\n[Service]\nX")).is_err());
        assert!(Image::new(pinned("r/a b")).is_err());
        let remote = Image::new(pinned("r/a")).unwrap();
        assert!(!remote.is_local());
    }

    #[test]
    fn local_image_refs_validate_app_and_hex() {
        let hex = "a".repeat(64);
        let app = crate::Name::new("prospectus-web").unwrap();
        let built = Image::local(&app, &hex).unwrap();
        assert!(built.is_local());
        assert_eq!(
            built.as_str(),
            format!("{LOCAL_PREFIX}prospectus-web:{hex}")
        );
        assert_eq!(Image::new(built.as_str()).unwrap(), built);

        assert!(Image::local(&app, &"A".repeat(64)).is_err());
        assert!(Image::local(&app, &"a".repeat(63)).is_err());
        assert!(Image::new(format!("{LOCAL_PREFIX}Bad:{hex}")).is_err());
        assert!(Image::new(format!("{LOCAL_PREFIX}prospectus-web:{hex}:extra")).is_err());
    }
}
