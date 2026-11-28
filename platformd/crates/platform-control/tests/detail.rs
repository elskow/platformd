use platform_control::handler::detail::Detail;
use platform_core::Name;
use platform_runtime::workloads::{Lifecycle, State, WorkloadState};
use std::collections::BTreeMap;

fn state_with(workloads: &[(&str, Lifecycle, Option<&str>)]) -> State {
    State {
        generation: 4,
        backups: Default::default(),
        stopped_deployments: Default::default(),
        workloads: workloads
            .iter()
            .map(|(name, lifecycle, missing)| {
                (
                    name.to_string(),
                    WorkloadState {
                        kind: platform_core::Kind::Web,
                        deployment: None,
                        lifecycle: *lifecycle,
                        port: 8101,
                        missing_env_file: missing.map(str::to_string),
                        since: 100,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn detail_explains_what_blocks_an_unconfigured_workload() {
    let state = state_with(&[(
        "go-hello",
        Lifecycle::Unconfigured,
        Some("/home/apps/.config/apps/go-hello.env (mode 644, want 600)"),
    )]);
    let detail = Detail::find(&state, &Name::new("go-hello").unwrap()).expect("found");
    assert_eq!(detail.lifecycle, "unconfigured");
    assert!(detail.missing_env_file.unwrap().contains("mode 644"));
    assert!(detail.next_step.unwrap().contains("retry"));
}

#[test]
fn detail_gives_a_next_step_only_when_action_is_needed() {
    let healthy = state_with(&[("go-hello", Lifecycle::Running, None)]);
    let detail = Detail::find(&healthy, &Name::new("go-hello").unwrap()).unwrap();
    assert!(detail.next_step.is_none());

    let failed = state_with(&[("go-hello", Lifecycle::Failed, None)]);
    let detail = Detail::find(&failed, &Name::new("go-hello").unwrap()).unwrap();
    assert!(detail.next_step.unwrap().contains("logs"));
}

#[test]
fn detail_serialises_without_null_noise() {
    let state = state_with(&[("go-hello", Lifecycle::Asleep, None)]);
    let json = Detail::find(&state, &Name::new("go-hello").unwrap())
        .unwrap()
        .to_json();
    assert!(!json.contains("null"), "{json}");
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["name"], "go-hello");
    assert_eq!(parsed["lifecycle"], "asleep");
}

#[test]
fn unknown_workload_has_no_detail() {
    let state = state_with(&[]);
    assert!(Detail::find(&state, &Name::new("nope-app").unwrap()).is_none());
}

#[test]
fn all_details_cover_every_workload() {
    let state = state_with(&[
        ("go-hello", Lifecycle::Running, None),
        ("py-worker", Lifecycle::Unconfigured, Some("missing")),
    ]);
    let all = Detail::all(&state);
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|d| d.name == "py-worker"));
}

#[test]
fn logs_are_only_attached_to_workloads_that_can_produce_them() {
    let asleep = state_with(&[("go-hello", Lifecycle::Asleep, None)]);
    let detail = Detail::find(&asleep, &Name::new("go-hello").unwrap())
        .unwrap()
        .with_logs(10);
    assert!(
        detail.recent_logs.is_empty(),
        "asleep workloads have no live logs"
    );
}

#[test]
fn log_failure_does_not_break_the_detail_view() {
    let failed = state_with(&[("go-hello", Lifecycle::Failed, None)]);
    let detail = Detail::find(&failed, &Name::new("go-hello").unwrap())
        .unwrap()
        .with_logs(5);
    assert_eq!(detail.lifecycle, "failed");
    assert!(detail.next_step.unwrap().contains("logs"));
}
