use platformd::runtime::envfiles::{path, read, write, ENV_MODE};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-env-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn write_creates_the_file_with_mode_0600() {
    let root = root("write");
    let path = write(&root, "go-hello", "K=v").expect("write");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "K=v");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, ENV_MODE, "env files must not be world-readable");
}

#[test]
fn write_creates_missing_parents() {
    let root = root("parents").join("deep").join("nested");
    write(&root, "go-hello", "K=v").expect("write");
    assert!(root.join("go-hello.env").is_file());
}

#[test]
fn read_returns_empty_for_a_missing_file() {
    let root = root("missing");
    assert_eq!(read(&root, "nope"), "");
}

#[test]
fn round_trip_preserves_content() {
    let root = root("roundtrip");
    write(&root, "go-hello", "A=1\nB=2\n").expect("write");
    assert_eq!(read(&root, "go-hello"), "A=1\nB=2\n");
}

#[test]
fn traversal_names_are_rejected() {
    let root = root("traversal");
    for evil in [
        "../escape",
        "..\\escape",
        "/abs",
        ".hidden",
        "..",
        "a/b",
        "",
    ] {
        assert_eq!(path(&root, evil), None, "{evil}");
        assert_eq!(read(&root, evil), "");
        assert!(write(&root, evil, "x").is_err(), "{evil}");
    }
    assert!(path(&root, "go-hello").is_some());
}
