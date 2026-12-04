use crate::Kind;

pub const FAILURE_WINDOW_SECS: u64 = 300;
pub const FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnitStatus {
    pub active: bool,
    pub activating: bool,
    pub bridge_active: bool,
    pub restart_count: u32,
}

impl UnitStatus {
    pub fn serving(&self, kind: Kind) -> bool {
        self.active && (self.bridge_active || !kind.socket_activated())
    }
}

pub fn has_flapped(status: &UnitStatus) -> bool {
    !status.active && !status.activating && status.restart_count >= FAILURE_THRESHOLD
}
