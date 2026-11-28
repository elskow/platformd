//! What counts as up: the health and summary rules for the console.
//!
//! The badge on a deployment card and the numbers under it are computed here,
//! over typed values. Views render the result and own no rules, which is what
//! keeps the badge and the count from contradicting each other.

use super::lifecycle::Lifecycle;
use platform_core::Kind;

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

/// One summary per deployment, sorted by name. A sleeping web member is up
/// while its deployment is, so a card whose members are all healthy reads
/// `running`; nothing is up in a `stopped` deployment even if a member reads
/// `asleep`.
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
        // A sleeping web member is up only while its socket is armed.
        // With the deployment stopped that is not the case, so the
        // count has to follow the badge down.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_asleep_is_not_healthy() {
        assert!(!is_healthy(Lifecycle::Asleep, &Kind::Service));
    }

    #[test]
    fn a_web_workload_asleep_is_still_healthy() {
        assert!(is_healthy(Lifecycle::Asleep, &Kind::Web));
        assert!(is_healthy(Lifecycle::Running, &Kind::Service));
        assert!(!is_healthy(Lifecycle::Stopped, &Kind::Web));
        assert!(!is_healthy(Lifecycle::Failed, &Kind::Web));
    }

    #[test]
    fn only_stopped_and_asleep_are_idle() {
        assert!(is_idle(Lifecycle::Stopped));
        assert!(is_idle(Lifecycle::Asleep));
        assert!(!is_idle(Lifecycle::Running));
        assert!(!is_idle(Lifecycle::Failed));
        assert!(!is_idle(Lifecycle::Waking));
        assert!(!is_idle(Lifecycle::Unconfigured));
    }

    #[test]
    fn an_all_healthy_deployment_reads_as_running() {
        let statuses = deployments(vec![
            ("shop".to_string(), Lifecycle::Running, Kind::Service),
            ("shop".to_string(), Lifecycle::Asleep, Kind::Web),
        ]);
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].state, DeploymentState::Running);
        assert_eq!(statuses[0].healthy, 2);
        assert_eq!(statuses[0].total, 2);
    }

    #[test]
    fn a_stopped_deployment_counts_nothing_up() {
        let statuses = deployments(vec![
            ("shop".to_string(), Lifecycle::Stopped, Kind::Service),
            ("shop".to_string(), Lifecycle::Asleep, Kind::Web),
        ]);
        assert_eq!(statuses[0].state, DeploymentState::Stopped);
        assert_eq!(
            statuses[0].healthy, 0,
            "the count must agree with the badge: a disarmed socket is not up"
        );
    }

    #[test]
    fn a_half_up_deployment_is_partial() {
        let statuses = deployments(vec![
            ("shop".to_string(), Lifecycle::Running, Kind::Service),
            ("shop".to_string(), Lifecycle::Failed, Kind::Web),
        ]);
        assert_eq!(statuses[0].state, DeploymentState::Partial);
        assert_eq!(statuses[0].healthy, 1);
    }

    #[test]
    fn deployments_come_out_sorted_by_name() {
        let statuses = deployments(vec![
            ("zeta".to_string(), Lifecycle::Running, Kind::Service),
            ("alpha".to_string(), Lifecycle::Running, Kind::Service),
        ]);
        let names: Vec<&str> = statuses.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta"]);
    }

    #[test]
    fn counts_partition_the_fleet() {
        let counts = count_lifecycles([
            Lifecycle::Running,
            Lifecycle::Asleep,
            Lifecycle::Failed,
            Lifecycle::Unconfigured,
            Lifecycle::Stopped,
            Lifecycle::Waking,
        ]);
        assert_eq!(
            counts,
            LifecycleCounts {
                running: 1,
                asleep: 1,
                failed: 1,
                unconfigured: 1,
                total: 6,
            }
        );
    }
}
