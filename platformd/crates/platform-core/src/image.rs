use serde::{Deserialize, Deserializer};

pub const DIGEST_PREFIX: &str = "sha256:";
pub const DIGEST_HEX_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("image {0:?} must be pinned by a sha256 digest")]
pub struct ImageError(pub String);

impl Image {
    pub fn new(raw: impl Into<String>) -> Result<Self, ImageError> {
        let raw = raw.into();
        let (repository, digest) = raw
            .rsplit_once('@')
            .ok_or_else(|| ImageError(raw.clone()))?;
        let hex = digest
            .strip_prefix(DIGEST_PREFIX)
            .ok_or_else(|| ImageError(raw.clone()))?;
        let pinned = hex.len() == DIGEST_HEX_LEN && hex.chars().all(|c| c.is_ascii_hexdigit());
        if repository.is_empty()
            || !pinned
            || crate::validation::violation::has_control_chars(repository)
        {
            return Err(ImageError(raw));
        }
        Ok(Image(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn digest(&self) -> &str {
        self.0.rsplit_once('@').map_or("", |(_, digest)| digest)
    }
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
        assert!(Image::new(pinned("r/a")).is_ok());
    }
}
