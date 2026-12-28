use platform_domain::{Kind, Lifecycle};

pub fn is_healthy(lifecycle: Lifecycle, kind: &Kind) -> bool {
    match lifecycle {
        Lifecycle::Running | Lifecycle::Frozen => true,
        Lifecycle::Asleep => *kind == Kind::Web,
        _ => false,
    }
}

pub fn is_idle(lifecycle: Lifecycle) -> bool {
    matches!(lifecycle, Lifecycle::Stopped | Lifecycle::Asleep)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeploymentState {
    Running,
    Frozen,
    Asleep,
    Stopped,
    Partial,
}

impl DeploymentState {
    pub fn as_str(self) -> &'static str {
        match self {
            DeploymentState::Running => "running",
            DeploymentState::Frozen => "frozen",
            DeploymentState::Asleep => "asleep",
            DeploymentState::Stopped => "stopped",
            DeploymentState::Partial => "partial",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploymentStatus {
    pub name: String,
    pub running: usize,
    pub healthy: usize,
    pub total: usize,
    pub state: DeploymentState,
}

pub fn deployment_status(name: String, members: &[(Lifecycle, Kind)]) -> DeploymentStatus {
    let running = members
        .iter()
        .filter(|(lifecycle, _)| *lifecycle == Lifecycle::Running)
        .count();
    let mut healthy = members
        .iter()
        .filter(|(lifecycle, kind)| is_healthy(*lifecycle, kind))
        .count();
    let total = members.len();
    let all_frozen = total > 0
        && members
            .iter()
            .all(|(lifecycle, _)| *lifecycle == Lifecycle::Frozen);
    let all_asleep = total > 0
        && members
            .iter()
            .all(|(lifecycle, _)| *lifecycle == Lifecycle::Asleep);
    let state = if all_frozen {
        DeploymentState::Frozen
    } else if all_asleep {
        healthy = 0;
        DeploymentState::Asleep
    } else if healthy == total {
        DeploymentState::Running
    } else if running == 0 && members.iter().all(|(lifecycle, _)| is_idle(*lifecycle)) {
        healthy = 0;
        DeploymentState::Stopped
    } else {
        DeploymentState::Partial
    };
    DeploymentStatus {
        name,
        running,
        healthy,
        total,
        state,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LifecycleCounts {
    pub running: usize,
    pub asleep: usize,
    pub failed: usize,
    pub unconfigured: usize,
    pub total: usize,
}

pub fn count_lifecycles(lifecycles: impl IntoIterator<Item = Lifecycle>) -> LifecycleCounts {
    let mut counts = LifecycleCounts::default();
    for lifecycle in lifecycles {
        match lifecycle {
            Lifecycle::Running => counts.running += 1,
            Lifecycle::Asleep | Lifecycle::Frozen => counts.asleep += 1,
            Lifecycle::Failed => counts.failed += 1,
            Lifecycle::Unconfigured => counts.unconfigured += 1,
            Lifecycle::Stopped | Lifecycle::Waking => {}
        }
        counts.total += 1;
    }
    counts
}
