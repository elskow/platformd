use platform_domain::{Name, Port, SOCKET_RANGE};
use std::collections::BTreeSet;

use super::error::ContractError;
use crate::runtime::Ports;

#[derive(Debug)]
pub struct PortAllocator<'a> {
    ledger: &'a Ports,
    used: BTreeSet<u16>,
}

impl<'a> PortAllocator<'a> {
    pub fn new(ledger: &'a Ports, taken: impl IntoIterator<Item = u16>) -> Self {
        let mut used: BTreeSet<u16> = ledger.values().collect();
        used.extend(taken);
        PortAllocator { ledger, used }
    }

    pub fn allocate(&mut self, name: &Name, explicit: Option<u16>) -> Result<u16, ContractError> {
        let recorded: Option<Port> = self.ledger.recorded(name);
        if let Some(port) = explicit {
            if !SOCKET_RANGE.contains(&port) {
                return Err(ContractError::OutsidePool { port });
            }
            if let Some(recorded) = recorded {
                if recorded.get() != port {
                    return Err(ContractError::PortChanged {
                        name: name.clone(),
                        recorded: recorded.get(),
                        requested: port,
                    });
                }
            }
            let owned = recorded.is_some_and(|recorded| recorded.get() == port);
            if !owned && self.used.contains(&port) {
                return Err(ContractError::PortTaken { port });
            }
            self.used.insert(port);
            return Ok(port);
        }
        if let Some(recorded) = recorded {
            self.used.insert(recorded.get());
            return Ok(recorded.get());
        }
        for port in SOCKET_RANGE {
            if !self.used.contains(&port) {
                self.used.insert(port);
                return Ok(port);
            }
        }
        Err(ContractError::PoolExhausted)
    }
}
