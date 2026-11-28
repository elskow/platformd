use platform_control::admin::{reconcile_now, Detail};
use platform_core::Name;
use platform_runtime::config::Config;
use platform_runtime::workloads::{Lifecycle, State, WorkloadState};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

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

fn fixture(tag: &str) -> (PathBuf, Config) {
    let home = std::env::temp_dir().join(format!("platform-admin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("envs")).unwrap();
    std::fs::write(
        home.join("apps.yaml"),
        format!(
            "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/a@sha256:{}\n    port: 8101\n    env_file: go-hello.env\n",
            "a".repeat(64)
        ),
    )
    .unwrap();
    let config = Config::parse(
        "manage_systemd = false\n[git]\napps_yaml_path = \"apps.yaml\"\n[paths]\nenv_files = \"envs\"\nstate = \"state.json\"\nsnapshot = \"status.json\"\nports_tbl = \"ports.tbl\"\n",
    )
    .expect("config");
    (home, config)
}

#[test]
fn reconcile_now_reports_what_it_did() {
    let (home, config) = fixture("reconcile");
    let summary = reconcile_now(&config, &home).expect("tick");
    assert_eq!(summary.apps_seen, 1);
    assert_eq!(summary.configured, 0);
    assert_eq!(summary.unconfigured, vec!["go-hello".to_string()]);
    assert_eq!(summary.transitioned, vec!["go-hello".to_string()]);
}

#[test]
fn reconcile_now_is_idempotent_without_changes() {
    let (home, config) = fixture("idempotent");
    reconcile_now(&config, &home).expect("first");
    let second = reconcile_now(&config, &home).expect("second");
    assert!(second.transitioned.is_empty(), "no work on the second pass");
}

#[test]
fn reconcile_now_promotes_once_the_env_file_appears() {
    let (home, config) = fixture("promote");
    reconcile_now(&config, &home).expect("first");

    let env = home.join("envs/go-hello.env");
    std::fs::write(&env, "K=v").unwrap();
    std::fs::set_permissions(&env, std::fs::Permissions::from_mode(0o600)).unwrap();

    let summary = reconcile_now(&config, &home).expect("second");
    assert_eq!(summary.configured, 1);
    assert!(summary.unconfigured.is_empty());
}

#[test]
fn reconcile_now_surfaces_a_structural_rejection() {
    let (home, config) = fixture("reject");
    std::fs::write(home.join("apps.yaml"), "apps:\n  - name: BAD NAME\n").unwrap();
    assert!(reconcile_now(&config, &home).is_err());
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
