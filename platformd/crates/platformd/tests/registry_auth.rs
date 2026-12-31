use platformd::runtime::registry_auth::{
    basic_auth, ensure_secure, load, store, AuthError, File, AUTH_MODE,
};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-auth-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn basic_auth_encodes_user_and_password() {
    assert_eq!(basic_auth("user", "pass"), "dXNlcjpwYXNz");
}

#[test]
fn missing_file_loads_empty() {
    let file = load(&dir("missing").join("auth.json")).expect("load");
    assert_eq!(file.auths.len(), 0);
}

#[test]
fn store_round_trip_is_podman_shaped_and_owner_only() {
    let path = dir("roundtrip").join("auth.json");
    let mut file = File::default();
    file.insert("ghcr.io", basic_auth("octo", "token"));
    store(&path, &file).expect("store");
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains("\"ghcr.io\""), "{raw}");
    assert!(raw.contains("\"auth\""), "{raw}");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, AUTH_MODE, "credentials must not be world-readable");
    let back = load(&path).expect("load");
    assert_eq!(
        back.basic("ghcr.io"),
        Some(basic_auth("octo", "token").as_str())
    );
    assert_eq!(back.basic("docker.io"), None);
}

#[test]
fn ensure_secure_rejects_group_readable_files() {
    let path = dir("mode").join("auth.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{}").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let Err(AuthError::BadMode { mode, .. }) = ensure_secure(&path) else {
        panic!("expected BadMode");
    };
    assert_eq!(mode, 0o640);
}

#[test]
fn ensure_secure_passes_when_missing() {
    ensure_secure(&dir("absent").join("auth.json")).expect("missing is fine");
}

#[test]
fn remove_drops_only_the_named_host() {
    let mut file = File::default();
    file.insert("a.io", "x".into());
    file.insert("b.io", "y".into());
    assert!(file.remove("a.io"));
    assert!(!file.remove("a.io"));
    assert_eq!(file.hosts(), vec!["b.io"]);
}
