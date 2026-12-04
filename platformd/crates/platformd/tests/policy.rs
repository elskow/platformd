use platformd::runtime::policy::{Activity, AuthPolicy, Policy, Refresh, Seconds};
use std::num::NonZeroUsize;
use std::time::Duration;

#[test]
fn the_defaults_are_the_documented_policy() {
    let policy = Policy::default();
    assert_eq!(policy.api.max_connections.get(), 64);
    assert_eq!(policy.api.shed_drain_bytes.get(), 16 * 1024);
    assert_eq!(
        policy.auth.proof_workers, None,
        "omitted means one per core"
    );
    assert_eq!(policy.auth.proof_queue.get(), 8);
    assert_eq!(policy.refresh.watched, Seconds::from_static(5));
    assert_eq!(policy.refresh.idle.get(), Duration::from_secs(60));
    assert_eq!(policy.refresh.quantum.get(), Duration::from_millis(250));
    assert_eq!(policy.fleet.max_apps.get(), 24);
    assert_eq!(policy.fleet.budget_mib, 1536);
}

#[test]
fn a_partial_policy_keeps_the_other_defaults() {
    let policy: Policy = toml::from_str("[api]\nmax_connections = 8\n").expect("valid policy");
    assert_eq!(
        policy.api.max_connections,
        NonZeroUsize::new(8).expect("8 is non-zero")
    );
    assert_eq!(policy.api.shed_drain_bytes.get(), 16 * 1024);
    assert_eq!(policy.refresh.idle.get(), Duration::from_secs(60));
    assert_eq!(policy.fleet.max_apps.get(), 24);
}

#[test]
fn the_fleet_limits_are_configuration() {
    let policy: Policy =
        toml::from_str("[fleet]\nmax_apps = 8\nbudget_mib = 512\n").expect("valid fleet policy");
    assert_eq!(policy.fleet.max_apps.get(), 8);
    assert_eq!(policy.fleet.budget_mib, 512);
}

#[test]
fn zero_limits_are_rejected_at_parse_time() {
    assert!(
        toml::from_str::<Policy>("[api]\nmax_connections = 0").is_err(),
        "a zero connection cap is not a policy"
    );
    assert!(
        toml::from_str::<Policy>("[refresh]\nwatched = 0").is_err(),
        "a zero refresh interval is not a policy"
    );
    assert!(
        toml::from_str::<Policy>("[fleet]\nmax_apps = 0").is_err(),
        "a fleet of zero apps is not a policy"
    );
    assert!(
        toml::from_str::<Policy>("[policy]\napi = 1").is_err(),
        "typoed tables are rejected, not ignored"
    );
}

#[test]
fn refresh_is_due_when_watched_or_when_the_heartbeat_elapsed() {
    let refresh = Policy::default().refresh;
    assert_eq!(refresh.due(Activity::Watched, Duration::ZERO), Refresh::Due);
    assert_eq!(
        refresh.due(Activity::Idle, Duration::from_secs(30)),
        Refresh::Skip
    );
    assert_eq!(
        refresh.due(Activity::Idle, Duration::from_secs(60)),
        Refresh::Due
    );
}

#[test]
fn an_oversized_proof_pool_is_a_config_error() {
    assert!(
        toml::from_str::<Policy>("[auth]\nproof_workers = 8").is_err(),
        "silently clamping a configured 8 to 4 hides operator error"
    );
    assert!(toml::from_str::<Policy>("[auth]\nproof_workers = 2").is_ok());
}

#[test]
fn proof_workers_default_to_the_cores_and_are_clamped() {
    let workers = Policy::default().auth.workers();
    assert!((1..=4).contains(&workers), "{workers}");
    let pinned = AuthPolicy {
        proof_workers: NonZeroUsize::new(16),
        ..AuthPolicy::default()
    };
    assert_eq!(
        pinned.workers(),
        4,
        "a stray 16 must not become a memory bomb"
    );
}
