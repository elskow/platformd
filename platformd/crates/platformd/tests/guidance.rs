use platformd::runtime::workloads::{Lifecycle, WorkloadState};
use platformd::views::guidance::{for_workload, Guidance};

fn workload(lifecycle: Lifecycle) -> WorkloadState {
    WorkloadState {
        kind: platform_domain::Kind::Web,
        deployment: None,
        lifecycle,
        port: 8101,
        missing_env_file: None,
        since: 0,
        last_active: 0,
        last_bridge_cpu_usec: 0,
    }
}

#[test]
fn unconfigured_names_the_next_step() {
    let guidance = for_workload(&workload(Lifecycle::Unconfigured));
    assert_eq!(guidance.remedy_text(), "Add its secrets, then retry.");
    assert_eq!(
        guidance.detail_text(),
        "No traffic until the secrets file exists."
    );
}

#[test]
fn failed_points_at_the_logs() {
    let guidance = for_workload(&workload(Lifecycle::Failed));
    assert!(guidance.remedy_text().contains("logs"));
    assert!(guidance.detail_text().contains("crashing"));
}

#[test]
fn a_healthy_workload_needs_no_action() {
    let guidance = for_workload(&workload(Lifecycle::Running));
    assert_eq!(guidance, Guidance::default());
}

#[test]
fn sleeping_and_waking_explain_themselves_without_an_action() {
    for lifecycle in [Lifecycle::Asleep, Lifecycle::Waking] {
        let guidance = for_workload(&workload(lifecycle));
        assert!(guidance.remedy.is_none(), "{lifecycle:?} needs no action");
        assert!(!guidance.detail_text().is_empty(), "{lifecycle:?} explains");
    }
}

#[test]
fn every_remedy_is_a_sentence_without_a_dash() {
    for lifecycle in [
        Lifecycle::Unconfigured,
        Lifecycle::Failed,
        Lifecycle::Stopped,
    ] {
        let remedy = for_workload(&workload(lifecycle)).remedy_text();
        assert!(remedy.ends_with('.'), "{remedy} reads as a sentence");
        assert!(!remedy.contains('-'), "{remedy} keeps no em dash");
    }
}
