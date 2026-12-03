use super::lifecycle::Lifecycle;
use platform_domain::Kind;

pub fn is_healthy(lifecycle: Lifecycle, kind: &Kind) -> bool {
    match lifecycle {
        Lifecycle::Running => true,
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
    Stopped,
    Partial,
}

impl DeploymentState {
    pub fn as_str(self) -> &'static str {
        match self {
            DeploymentState::Running => "running",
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

impl DeploymentStatus {
    pub fn target_unit(&self) -> String {
        format!("deployment-{}.target", self.name)
    }
}

pub fn deployments(
    members: impl IntoIterator<Item = (String, Lifecycle, Kind)>,
) -> Vec<DeploymentStatus> {
    let mut grouped: std::collections::BTreeMap<String, Vec<(Lifecycle, Kind)>> =
        std::collections::BTreeMap::new();
    for (deployment, lifecycle, kind) in members {
        grouped
            .entry(deployment)
            .or_default()
            .push((lifecycle, kind));
    }
    grouped
        .into_iter()
        .map(|(name, members)| summarize(name, &members))
        .collect()
}

fn summarize(name: String, members: &[(Lifecycle, Kind)]) -> DeploymentStatus {
    let running = members
        .iter()
        .filter(|(lifecycle, _)| *lifecycle == Lifecycle::Running)
        .count();
    let mut healthy = members
        .iter()
        .filter(|(lifecycle, kind)| is_healthy(*lifecycle, kind))
        .count();
    let total = members.len();
    let state = if healthy == total {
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
            Lifecycle::Asleep => counts.asleep += 1,
            Lifecycle::Failed => counts.failed += 1,
            Lifecycle::Unconfigured => counts.unconfigured += 1,
            Lifecycle::Stopped | Lifecycle::Waking => {}
        }
        counts.total += 1;
    }
    counts
}
