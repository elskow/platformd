use serde::{Deserialize, Deserializer};

pub const SOCKET_RANGE: std::ops::RangeInclusive<u16> = 8100..=8199;
pub const CONTAINER_OFFSET: u16 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Port(u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("port {0} outside 8100-8199")]
pub struct PortRangeError(pub u16);

impl Port {
    pub fn new(raw: u16) -> Result<Self, PortRangeError> {
        if SOCKET_RANGE.contains(&raw) {
            Ok(Port(raw))
        } else {
            Err(PortRangeError(raw))
        }
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub fn container(self) -> u16 {
        self.0 + CONTAINER_OFFSET
    }
}

impl std::fmt::Display for Port {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<'de> Deserialize<'de> for Port {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u16::deserialize(deserializer)?;
        Port::new(raw).map_err(serde::de::Error::custom)
    }
}
