use platform_domain::Name;
use platformd::runtime::Ports;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-ports-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: the temp dir must be creatable");
    dir
}

fn app(name: &str) -> platform_domain::App {
    serde_yaml::from_str(&format!(
        "name: {name}\nimage: ghcr.io/x/a@sha256:{}\n",
        "a".repeat(64)
    ))
    .expect("fixture: the generated app yaml must parse")
}

#[test]
fn missing_table_is_empty() {
    let dir = tmpdir("missing");
    let path = dir.join("ports.tbl");
    let mut ports = Ports::load(&path).unwrap();
    let entries = ports.assign(&[app("go-hello")]).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1.get(), 8100);
    assert!(!path.exists());
}

#[test]
fn appends_and_reloads() {
    let dir = tmpdir("append");
    let path = dir.join("ports.tbl");
    let apps = [app("go-hello"), app("py-worker")];
    let mut ports = Ports::load(&path).unwrap();
    let entries = ports.assign(&apps).unwrap();
    assert_eq!(entries.len(), 2);
    Ports::append(&path, &entries).unwrap();

    let mut reloaded = Ports::load(&path).unwrap();
    assert!(
        reloaded.assign(&apps).unwrap().is_empty(),
        "second pass adds nothing"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "go-hello 8100\npy-worker 8101\n"
    );
}

#[test]
fn assigns_stable_slots_for_life() {
    let dir = tmpdir("life");
    let path = dir.join("ports.tbl");
    std::fs::write(&path, "go-hello 8101\n").unwrap();
    let mut ports = Ports::load(&path).unwrap();
    assert_eq!(ports.assign(&[app("go-hello")]).unwrap().len(), 0);
    assert_eq!(
        ports
            .recorded(&Name::new("go-hello").unwrap())
            .unwrap()
            .get(),
        8101
    );
    let entries = ports.assign(&[app("second")]).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1.get(), 8100);
}

#[test]
fn rejects_malformed_table() {
    let dir = tmpdir("malformed");
    for (tag, content) in [
        ("noport", "go-hello\n"),
        ("badport", "go-hello abc\n"),
        ("outofrange", "go-hello 22\n"),
        ("dup", "go-hello 8101\ngo-hello 8102\n"),
    ] {
        let path = dir.join(format!("{tag}.tbl"));
        std::fs::write(&path, content).unwrap();
        assert!(Ports::load(&path).is_err(), "{tag} should be rejected");
    }
}

#[test]
fn append_is_noop_for_empty_input() {
    let dir = tmpdir("noop");
    let path = dir.join("ports.tbl");
    Ports::append(&path, &[]).unwrap();
    assert!(!path.exists());
}

#[test]
fn remove_releases_deleted_app_ports() {
    let dir = tmpdir("remove");
    let path = dir.join("ports.tbl");
    std::fs::write(&path, "go-hello 8101\npy-worker 8102\n").unwrap();
    let gone = Name::new("go-hello").unwrap();
    assert_eq!(Ports::remove(&path, &[gone]).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "py-worker 8102\n");
    let mut reloaded = Ports::load(&path).unwrap();
    let entries = reloaded.assign(&[app("replacement")]).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1.get(), 8100);
}
