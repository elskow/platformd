use serde::{Deserialize, Deserializer};
use std::fmt;

pub const MAX_HOST_LEN: usize = 253;
pub const MAX_LABEL_LEN: usize = 63;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct Host(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid host {0:?}")]
pub struct HostError(pub String);

impl Host {
    pub fn new(raw: impl Into<String>) -> Result<Self, HostError> {
        let raw = raw.into().trim().trim_end_matches('.').to_ascii_lowercase();
        if is_valid(&raw) {
            Ok(Host(raw))
        } else {
            Err(HostError(raw))
        }
    }

    pub fn with_suffix(name: &crate::name::Name, suffix: &str) -> Result<Self, HostError> {
        let suffix = suffix.trim().trim_matches('.');
        if suffix.is_empty() {
            return Host::new(name.as_str());
        }
        Host::new(format!("{}.{}", name.as_str(), suffix))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Host {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(de)?;
        Host::new(raw).map_err(serde::de::Error::custom)
    }
}

fn is_valid(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_HOST_LEN {
        return false;
    }
    raw.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= MAX_LABEL_LEN
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::Name;

    #[test]
    fn accepts_ordinary_hosts() {
        assert!(Host::new("go-hello.stupid.helmyl.com").is_ok());
        assert!(Host::new("a.b").is_ok());
        assert!(Host::new("localhost").is_ok());
    }

    #[test]
    fn normalises_case_and_trailing_dot() {
        assert_eq!(
            Host::new("Go-Hello.Example.COM.").unwrap().as_str(),
            "go-hello.example.com"
        );
    }

    #[test]
    fn rejects_hostile_input() {
        for raw in [
            "",
            "a..b",
            "-lead.example",
            "trail-.example",
            "has space.example",
            "semi;colon.example",
            "newline\nexample",
            "slash/example",
        ] {
            assert!(Host::new(raw).is_err(), "{raw:?} should be rejected");
        }
    }

    #[test]
    fn rejects_overlong_parts() {
        let label = "a".repeat(MAX_LABEL_LEN + 1);
        assert!(Host::new(format!("{label}.example")).is_err());
        let many = std::iter::repeat_n("abcd", 70)
            .collect::<Vec<_>>()
            .join(".");
        assert!(Host::new(many).is_err());
    }

    #[test]
    fn builds_from_name_and_suffix() {
        let name = Name::new("go-hello").unwrap();
        assert_eq!(
            Host::with_suffix(&name, "stupid.helmyl.com")
                .unwrap()
                .as_str(),
            "go-hello.stupid.helmyl.com"
        );
        assert_eq!(
            Host::with_suffix(&name, ".stupid.helmyl.com.")
                .unwrap()
                .as_str(),
            "go-hello.stupid.helmyl.com"
        );
        assert_eq!(Host::with_suffix(&name, "").unwrap().as_str(), "go-hello");
    }
}
