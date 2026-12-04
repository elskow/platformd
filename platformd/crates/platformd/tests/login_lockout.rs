use platformd::auth::{
    login_check, login_finish, login_prepare, AccountError, Accounts, AuthState, LoginAttempt,
    LoginOutcome, Proof, Role, Sessions,
};
use std::net::IpAddr;

const PASSWORD: &str = "correct-horse-battery";

const T0: u64 = 1_700_000_000;

fn auth() -> AuthState {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", PASSWORD, T0)
        .expect("bootstrap");
    auth.accounts
        .register("viewer", "viewer-password", Role::Viewer, T0)
        .expect("viewer");
    auth
}

fn attempt(auth: &mut AuthState, user: &str, provided: &str, now: u64) -> LoginOutcome {
    let prepared = login_prepare(auth, user, now, None);
    let proof = login_check(&prepared, provided).expect("the proof pool is available");
    login_finish(auth, prepared, proof, now)
}

#[test]
fn the_eighth_failure_locks_out_even_the_right_password() {
    let mut auth = auth();
    for tick in 0..7u64 {
        let outcome = attempt(&mut auth, "owner", "wrong-password", T0 + tick);
        assert_eq!(
            outcome,
            LoginOutcome::Rejected,
            "failure {tick} is still under the threshold"
        );
    }
    assert_eq!(
        attempt(&mut auth, "owner", "wrong-password", T0 + 7),
        LoginOutcome::Rejected
    );
    for now in [T0 + 8, T0 + 9, T0 + 10] {
        let outcome = attempt(&mut auth, "owner", PASSWORD, now);
        assert!(
            matches!(outcome, LoginOutcome::Locked { .. }),
            "the correct password must not clear a lockout: {outcome:?}"
        );
    }
}

#[test]
fn a_locked_attempt_never_hashes_a_password() {
    let mut auth = auth();
    for tick in 0..8u64 {
        attempt(&mut auth, "owner", "wrong-password", T0 + tick);
    }
    let prepared = login_prepare(&mut auth, "owner", T0 + 9, None);
    assert!(
        matches!(prepared, LoginAttempt::Locked { .. }),
        "prepare must short-circuit before any hashing: {prepared:?}"
    );
}

#[test]
fn an_unknown_account_still_runs_the_dummy_verify_and_fails() {
    let mut auth = auth();
    let prepared = login_prepare(&mut auth, "ghost", T0, None);
    let LoginAttempt::Check { hash, .. } = &prepared else {
        panic!("an unknown account is not locked: {prepared:?}");
    };
    assert!(hash.is_none(), "there is no stored hash to compare");
    assert!(
        !login_check(&prepared, "anything")
            .expect("the proof pool is available")
            .is_verified(),
        "an unknown account can never authenticate"
    );
}

#[test]
fn a_disabled_account_is_treated_as_unknown() {
    let mut auth = auth();
    auth.accounts.disable("viewer").expect("disable");
    let prepared = login_prepare(&mut auth, "viewer", T0, None);
    let LoginAttempt::Check { hash, .. } = &prepared else {
        panic!("not locked, just unknown: {prepared:?}");
    };
    assert!(hash.is_none(), "a disabled account leaks no hash");
    assert_eq!(
        login_check(&prepared, "viewer-password").expect("the proof pool is available"),
        Proof::Rejected,
        "a disabled account must not verify"
    );
}

#[test]
fn the_lock_key_separates_clients_by_ip() {
    let mut auth = auth();
    let first: IpAddr = "203.0.113.9".parse().expect("ip");
    for tick in 0..8u64 {
        let prepared = login_prepare(&mut auth, "owner", T0 + tick, Some(first));
        let proof = login_check(&prepared, "wrong-password").expect("the proof pool is available");
        login_finish(&mut auth, prepared, proof, T0 + tick);
    }
    let other: IpAddr = "198.51.100.4".parse().expect("ip");
    let prepared = login_prepare(&mut auth, "owner", T0 + 9, Some(other));
    assert!(
        matches!(prepared, LoginAttempt::Check { .. }),
        "one noisy address must not lock out everyone: {prepared:?}"
    );
}

#[test]
fn the_attempt_debug_never_shows_the_password_hash() {
    let mut auth = auth();
    let prepared = login_prepare(&mut auth, "owner", T0, None);
    let shown = format!("{prepared:?}");
    assert!(
        shown.contains("<redacted>"),
        "the hash field must be redacted, got {shown}"
    );
    assert!(
        !shown.contains("argon2"),
        "a password verifier leaked into Debug: {shown}"
    );
}

#[test]
fn disabling_an_account_after_the_password_check_denies_the_session() {
    let mut auth = auth();

    let prepared = login_prepare(&mut auth, "viewer", T0, None);
    let proof = login_check(&prepared, "viewer-password").expect("the proof pool is available");
    assert!(proof.is_verified(), "the password itself is correct");
    auth.accounts.disable("viewer").expect("disable");
    assert_eq!(
        login_finish(&mut auth, prepared, proof, T0),
        LoginOutcome::Rejected,
        "a disabled account must not get a session even with a valid proof"
    );
}

#[test]
fn a_disabled_owner_does_not_protect_the_last_active_owner() {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let mut accounts = Accounts::default();
    accounts
        .register("owner", PASSWORD, Role::Owner, T0)
        .expect("owner");
    accounts
        .register("spare", PASSWORD, Role::Owner, T0)
        .expect("spare");
    accounts.disable("spare").expect("disable spare");

    assert_eq!(
        accounts.set_role("owner", Role::Viewer),
        Err(AccountError::LastOwner),
        "a disabled owner must not let the last active owner be demoted"
    );
    assert_eq!(
        accounts.disable("owner"),
        Err(AccountError::LastOwner),
        "a disabled owner must not let the last active owner be disabled"
    );
    assert_eq!(
        accounts.remove("owner"),
        Err(AccountError::LastOwner),
        "a disabled owner must not let the last active owner be removed"
    );
    assert!(
        accounts.remove("spare").expect("remove the disabled owner"),
        "a disabled owner can still be removed"
    );
}
