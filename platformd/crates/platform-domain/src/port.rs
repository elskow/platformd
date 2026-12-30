use crate::app::App;
use crate::name::Name;
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};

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

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Ports(BTreeMap<Name, Port>);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PortConflict {
    #[error("no free internal proxy ports left in 8100-8199")]
    PoolExhausted,
}

impl From<BTreeMap<Name, Port>> for Ports {
    fn from(table: BTreeMap<Name, Port>) -> Self {
        Ports(table)
    }
}

impl Ports {
    pub fn recorded(&self, name: &Name) -> Option<Port> {
        self.0.get(name).copied()
    }

    pub fn values(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.values().map(|port| port.get())
    }

    pub fn into_map(self) -> BTreeMap<Name, Port> {
        self.0
    }

    pub fn assign<'a>(
        &mut self,
        apps: impl IntoIterator<Item = &'a App>,
    ) -> Result<Vec<(Name, Port)>, PortConflict> {
        let mut used: BTreeSet<u16> = self.0.values().map(|port| port.get()).collect();
        let mut new_entries = Vec::new();
        for app in apps {
            if !app.exposes_route() {
                continue;
            }
            if self.0.contains_key(&app.name) {
                continue;
            }
            let Some(slot) = SOCKET_RANGE.clone().find(|port| !used.contains(port)) else {
                return Err(PortConflict::PoolExhausted);
            };
            let port = Port(slot);
            used.insert(slot);
            self.0.insert(app.name.clone(), port);
            new_entries.push((app.name.clone(), port));
        }
        Ok(new_entries)
    }

    pub fn preview_assign<'a>(
        &self,
        apps: impl IntoIterator<Item = &'a App>,
    ) -> Result<Ports, PortConflict> {
        let mut cloned = self.clone();
        let _ = cloned.assign(apps)?;
        Ok(cloned)
    }
}
