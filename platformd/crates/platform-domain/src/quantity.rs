use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mem(u32);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid mem {0:?}, want e.g. 64MiB or 1GiB")]
pub struct MemError(pub String);

impl Mem {
    pub fn mib(raw: u32) -> Self {
        Mem(raw)
    }

    pub fn parse(raw: &str) -> Result<Self, MemError> {
        let idx = raw
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(|| MemError(raw.to_string()))?;
        let (number, unit) = raw.split_at(idx);
        let value: u32 = number
            .trim()
            .parse()
            .map_err(|_| MemError(raw.to_string()))?;
        match unit {
            "MiB" => Ok(Mem(value)),
            "GiB" => value
                .checked_mul(1024)
                .map(Mem)
                .ok_or_else(|| MemError(raw.to_string())),
            _ => Err(MemError(raw.to_string())),
        }
    }

    pub fn mib_value(self) -> u32 {
        self.0
    }

    pub fn systemd_value(&self) -> String {
        format!("{}M", self.0)
    }
}

impl std::fmt::Display for Mem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}MiB", self.0)
    }
}

impl<'de> Deserialize<'de> for Mem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Mem::parse(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duration(u64);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid duration {0:?}, want e.g. 10m, 15s or 2h")]
pub struct DurationError(pub String);

impl Duration {
    pub fn secs(raw: u64) -> Self {
        Duration(raw)
    }

    pub fn parse(raw: &str) -> Result<Self, DurationError> {
        let idx = raw
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(|| DurationError(raw.to_string()))?;
        let (number, unit) = raw.split_at(idx);
        let value: u64 = number.parse().map_err(|_| DurationError(raw.to_string()))?;
        let secs = match unit {
            "s" => Some(value),
            "m" => value.checked_mul(60),
            "h" => value.checked_mul(3600),
            _ => None,
        };
        secs.map(Duration).ok_or(DurationError(raw.to_string()))
    }

    pub fn secs_value(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for Duration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}s", self.0)
    }
}

impl<'de> Deserialize<'de> for Duration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Duration::parse(&raw).map_err(serde::de::Error::custom)
    }
}
