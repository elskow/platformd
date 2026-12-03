use crate::kind::Kind;
use crate::port::{Port, PortRangeError, CONTAINER_OFFSET, SOCKET_RANGE};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeclaredPort {
    Managed(Port),
    Native(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DeclaredPortError {
    #[error(transparent)]
    Managed(#[from] PortRangeError),
    #[error("service port {0} must be 1-65535")]
    Native(u16),
}

impl DeclaredPort {
    pub fn new(raw: u16) -> Result<Self, DeclaredPortError> {
        if SOCKET_RANGE.contains(&raw) {
            return Ok(DeclaredPort::Managed(Port::new(raw)?));
        }
        if raw == 0 {
            return Err(DeclaredPortError::Native(raw));
        }
        Ok(DeclaredPort::Native(raw))
    }

    pub fn get(self) -> u16 {
        match self {
            DeclaredPort::Managed(port) => port.get(),
            DeclaredPort::Native(raw) => raw,
        }
    }

    pub fn container(self) -> u16 {
        match self {
            DeclaredPort::Managed(port) => port.container(),
            DeclaredPort::Native(raw) => raw,
        }
    }

    pub fn managed(self) -> Option<Port> {
        match self {
            DeclaredPort::Managed(port) => Some(port),
            DeclaredPort::Native(_) => None,
        }
    }

    pub fn fits(self, kind: Kind) -> bool {
        matches!(
            (kind, self),
            (Kind::Web, DeclaredPort::Managed(_))
                | (Kind::Service | Kind::Job, DeclaredPort::Native(_))
        )
    }

    pub fn range_hint(self, kind: Kind) -> &'static str {
        match (kind, self) {
            (Kind::Web, _) => "web components use a managed port in 8100-8199",
            (Kind::Service | Kind::Job, DeclaredPort::Managed(_)) => {
                "services and jobs declare their own real port"
            }
            _ => "",
        }
    }
}

impl std::fmt::Display for DeclaredPort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.get())
    }
}

impl<'de> Deserialize<'de> for DeclaredPort {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u16::deserialize(deserializer)?;
        DeclaredPort::new(raw).map_err(serde::de::Error::custom)
    }
}

pub const NATIVE_MIN: u16 = 1;
pub const NATIVE_MAX: u16 = 65535;
pub const MANAGED_MAX: u16 = *SOCKET_RANGE.end();
pub const MANAGED_MIN: u16 = *SOCKET_RANGE.start();
pub const OFFSET: u16 = CONTAINER_OFFSET;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_managed_port_belongs_to_a_web_workload() {
        let port = DeclaredPort::new(8101).expect("managed");
        assert!(port.managed().is_some());
        assert_eq!(port.container(), 9101);
        assert!(port.fits(Kind::Web));
        assert!(!port.fits(Kind::Service));
    }

    #[test]
    fn a_native_port_belongs_to_a_service() {
        let port = DeclaredPort::new(5432).expect("native");
        assert!(port.managed().is_none());
        assert_eq!(port.container(), 5432);
        assert!(port.fits(Kind::Service));
        assert!(!port.fits(Kind::Web));
    }

    #[test]
    fn zero_is_rejected() {
        assert!(DeclaredPort::new(0).is_err());
    }

    #[test]
    fn the_hint_only_appears_for_a_mismatch() {
        let managed = DeclaredPort::new(8101).expect("managed");
        assert!(managed.range_hint(Kind::Service).contains("real port"));
        assert_eq!(
            managed.range_hint(Kind::Web),
            "web components use a managed port in 8100-8199"
        );
    }
}
