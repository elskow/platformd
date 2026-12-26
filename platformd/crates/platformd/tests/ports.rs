use platformd::runtime::Ports;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-ports-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: the temp dir must be creatable");
    dir
}

fn app(name: &str, port: u16) -> platform_domain::App {
    serde_yaml::from_str(&format!(
        "name: {name}\nprofile: go\nimage: ghcr.io/x/a@sha256:{}\nport: {port}\n",
        "a".repeat(64)
    ))
    .expect("fixture: the generated app yaml must parse")
}

#[test]
fn missing_table_is_empty() {
    let dir = tmpdir("missing");
    let path = dir.join("ports.tbl");
    let entries = Ports::load(&path)
        .unwrap()
        .enforce(&[app("go-hello", 8101)])
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert!(!path.exists());
}

#[test]
fn appends_and_reloads() {
    let dir = tmpdir("append");
    let path = dir.join("ports.tbl");
    let apps = [app("go-hello", 8101), app("py-worker", 8102)];
    let entries = Ports::load(&path).unwrap().enforce(&apps).unwrap();
    assert_eq!(entries.len(), 2);
    Ports::append(&path, &entries).unwrap();

    let reloaded = Ports::load(&path).unwrap();
    assert!(
        reloaded.enforce(&apps).unwrap().is_empty(),
        "second pass adds nothing"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "go-hello 8101\npy-worker 8102\n"
    );
}

#[test]
fn enforces_port_for_life() {
    let dir = tmpdir("life");
    let path = dir.join("ports.tbl");
    std::fs::write(&path, "go-hello 8101\n").unwrap();
    let ports = Ports::load(&path).unwrap();

    let err = ports.enforce(&[app("go-hello", 8103)]).unwrap_err();
    assert_eq!(
        err.to_string(),
        "port for life: go-hello was assigned 8101, spec says 8103"
    );

    let err = ports.enforce(&[app("intruder", 8101)]).unwrap_err();
    assert_eq!(err.to_string(), "port 8101 already belongs to go-hello");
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
fn table_keeps_name_to_port_mapping() {
    let dir = tmpdir("map");
    let path = dir.join("ports.tbl");
    std::fs::write(&path, "go-hello 8101\npy-worker 8102\n").unwrap();
    let ports = Ports::load(&path).unwrap();
    let apps = [app("go-hello", 8101), app("py-worker", 8102)];
    let entries = ports.enforce(&apps).unwrap();
    assert_eq!(entries, Vec::new());
    let err = ports.enforce(&[app("py-worker", 8103)]).unwrap_err();
    assert_eq!(
        err.to_string(),
        "port for life: py-worker was assigned 8102, spec says 8103"
    );
}

#[test]
fn remove_releases_deleted_app_ports() {
    let dir = tmpdir("remove");
    let path = dir.join("ports.tbl");
    std::fs::write(&path, "go-hello 8101\npy-worker 8102\n").unwrap();
    let gone = platform_domain::Name::new("go-hello").unwrap();
    assert_eq!(Ports::remove(&path, &[gone]).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "py-worker 8102\n");
    let reloaded = Ports::load(&path).unwrap();
    assert_eq!(
        reloaded.enforce(&[app("replacement", 8101)]).unwrap().len(),
        1
    );
}
