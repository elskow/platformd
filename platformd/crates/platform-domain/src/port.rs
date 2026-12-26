use crate::app::App;
use crate::name::Name;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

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
    #[error("port for life: {name} was assigned {recorded}, spec says {requested}")]
    PortChanged {
        name: Name,
        recorded: u16,
        requested: u16,
    },
    #[error("port {port} already belongs to {owner}")]
    PortTaken { port: u16, owner: Name },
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

    pub fn enforce<'a>(
        &self,
        apps: impl IntoIterator<Item = &'a App>,
    ) -> Result<Vec<(Name, Port)>, PortConflict> {
        let mut new_entries = Vec::new();
        let mut claimed_names: BTreeMap<Name, Port> = BTreeMap::new();
        let mut claimed_ports: BTreeMap<u16, Name> = BTreeMap::new();
        for app in apps {
            let Some(managed) = app.port.managed() else {
                continue;
            };
            if let Some(recorded) = self
                .0
                .get(&app.name)
                .or_else(|| claimed_names.get(&app.name))
            {
                if recorded.get() != app.port.get() {
                    return Err(PortConflict::PortChanged {
                        name: app.name.clone(),
                        recorded: recorded.get(),
                        requested: app.port.get(),
                    });
                }
                continue;
            }
            if let Some((owner, _)) = self.0.iter().find(|(_, port)| port.get() == app.port.get()) {
                return Err(PortConflict::PortTaken {
                    port: app.port.get(),
                    owner: owner.clone(),
                });
            }
            if let Some(owner) = claimed_ports.get(&app.port.get()) {
                return Err(PortConflict::PortTaken {
                    port: app.port.get(),
                    owner: owner.clone(),
                });
            }
            claimed_names.insert(app.name.clone(), managed);
            claimed_ports.insert(managed.get(), app.name.clone());
            new_entries.push((app.name.clone(), managed));
        }
        Ok(new_entries)
    }
}
