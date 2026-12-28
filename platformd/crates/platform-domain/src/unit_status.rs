use crate::Kind;

pub const FAILURE_WINDOW_SECS: u64 = 300;
pub const FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnitStatus {
    pub active: bool,
    pub activating: bool,
    pub frozen: bool,
    pub restart_count: u32,
}

impl UnitStatus {
    pub fn serving(&self, _kind: Kind) -> bool {
        self.active && !self.frozen
    }
}

pub fn has_flapped(status: &UnitStatus) -> bool {
    !status.active && status.restart_count >= FAILURE_THRESHOLD
}
