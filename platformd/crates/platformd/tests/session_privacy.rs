//! State files must not be readable by anyone but their owner.

use platformd::auth::{Accounts, AuditLog, Role, Sessions};
use std::os::unix::fs::PermissionsExt;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platformd-privacy-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn sessions_are_stored_owner_only() {
    let dir = temp_dir("sessions");
    let path = dir.join("sessions.json");
    let mut sessions = Sessions::default();
    sessions.create("owner", 1, 60);
    sessions.store(&path).expect("store");
    assert_eq!(
        mode(&path),
        0o600,
        "a session id is a bearer token; the file must be owner-only"
    );
}

#[test]
fn the_audit_log_is_stored_owner_only() {
    let dir = temp_dir("audit");
    let path = dir.join("audit.json");
    let mut audit = AuditLog::default();
    audit.record("owner", "signed in", None, None, 1);
    audit.store(&path).expect("store");
    assert_eq!(mode(&path), 0o600, "the audit log names users and actions");
}

#[test]
fn accounts_and_audit_land_in_a_created_directory() {
    let dir = temp_dir("nested").join("state");
    let mut accounts = Accounts::default();
    accounts
        .register("owner", "correct-horse-battery", Role::Owner, 1)
        .expect("register");
    let accounts_path = dir.join("accounts.json");
    accounts.store(&accounts_path).expect("store accounts");
    assert_eq!(mode(&accounts_path), 0o600, "password hashes are private");

    let audit_path = dir.join("audit.json");
    AuditLog::default().store(&audit_path).expect("store audit");
    assert!(
        audit_path.is_file(),
        "a missing parent is created, not fatal"
    );
}
