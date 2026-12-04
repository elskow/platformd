use platformd::runtime::config::Config;
use platformd::runtime::repo::{write_yaml, Repo};

fn temp_repo(tag: &str) -> Repo {
    let dir = std::env::temp_dir().join(format!("platform-repo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let repo = Repo::at(dir.join("repo"), "main");
    std::fs::create_dir_all(
        repo.yaml_path()
            .parent()
            .expect("fixture: apps.yaml always has a parent dir"),
    )
    .expect("fixture: the repo workdir must be creatable");
    repo.git(&["init", "-q"]).expect("fixture: git init");
    std::fs::write(repo.yaml_path(), "apps: []\n").expect("fixture: seeded apps.yaml");
    repo.git(&["add", "."]).expect("fixture: git add");
    repo.git(&["commit", "-q", "-m", "init"])
        .expect("fixture: the initial commit");
    repo
}

#[test]
fn round_trips_a_yaml_write() {
    let repo = temp_repo("roundtrip");
    write_yaml(&repo, "apps: []\n").unwrap();
    assert_eq!(repo.read().unwrap(), "apps: []\n");
}

#[test]
fn commit_moves_head() {
    let repo = temp_repo("commit");
    let before = repo.head();
    write_yaml(&repo, "apps: []\n# changed\n").unwrap();
    repo.commit("change").unwrap();
    assert_ne!(repo.head(), before);
}

#[test]
fn configured_yaml_path_drives_read_write_and_git_add() {
    let dir = std::env::temp_dir().join(format!("platform-repo-custom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut config = Config::default();
    config.git.apps_yaml_path = "spec/fleet.yaml".into();
    let repo = Repo::open(&config, &dir).expect("open");
    assert_eq!(repo.yaml_path(), dir.join("spec/fleet.yaml"));
    std::fs::create_dir_all(repo.yaml_path().parent().unwrap()).unwrap();
    repo.git(&["init", "-q"]).expect("fixture: git init");
    write_yaml(&repo, "apps: []\n").unwrap();
    assert_eq!(repo.read().unwrap(), "apps: []\n");
    repo.commit("add fleet").unwrap();
    assert_eq!(
        repo.git(&["show", "--name-only", "--pretty=format:"])
            .unwrap(),
        "spec/fleet.yaml"
    );
}
