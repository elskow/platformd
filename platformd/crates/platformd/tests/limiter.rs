use platformd::auth::limiter::{LOCKOUT_SECS, MAX_ATTEMPTS, WINDOW_SECS};
use platformd::auth::{LoginLimiter, Verdict};

#[test]
fn allows_until_the_threshold() {
    let mut limiter = LoginLimiter::default();
    for tick in 0..MAX_ATTEMPTS - 1 {
        limiter.record_failure("alice", 1000 + u64::from(tick));
    }
    assert!(matches!(limiter.check("alice", 1000), Verdict::Allowed));
}

#[test]
fn locks_after_the_threshold() {
    let mut limiter = LoginLimiter::default();
    for _ in 0..MAX_ATTEMPTS {
        limiter.record_failure("alice", 1000);
    }
    assert!(matches!(
        limiter.check("alice", 1000),
        Verdict::Locked { .. }
    ));
}

#[test]
fn lock_expires() {
    let mut limiter = LoginLimiter::default();
    for _ in 0..MAX_ATTEMPTS {
        limiter.record_failure("alice", 1000);
    }
    assert!(matches!(
        limiter.check("alice", 1000 + LOCKOUT_SECS + 1),
        Verdict::Allowed
    ));
}

#[test]
fn success_clears_failures() {
    let mut limiter = LoginLimiter::default();
    for _ in 0..MAX_ATTEMPTS - 1 {
        limiter.record_failure("alice", 1000);
    }
    limiter.record_success("alice");
    assert!(limiter.is_empty());
}

#[test]
fn failures_outside_the_window_do_not_accumulate() {
    let mut limiter = LoginLimiter::default();
    for round in 0..MAX_ATTEMPTS * 2 {
        limiter.record_failure("alice", 1000 + u64::from(round) * (WINDOW_SECS + 1));
    }
    assert!(matches!(
        limiter.check("alice", 10_000_000),
        Verdict::Allowed
    ));
}

#[test]
fn usernames_are_independent() {
    let mut limiter = LoginLimiter::default();
    for _ in 0..MAX_ATTEMPTS {
        limiter.record_failure("alice", 1000);
    }
    assert!(matches!(limiter.check("bob", 1000), Verdict::Allowed));
}
