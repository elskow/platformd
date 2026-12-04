use platform_domain::Limits;
use platform_domain::{parse, Readiness};
use platformd::runtime::{load_with, EnvFiles, ENV_FILE_MODE};
use std::os::unix::fs::PermissionsExt;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(extra: &str) -> String {
    format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8101\n{extra}"
    )
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-runtime-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: the temp dir must be creatable");
    dir
}

fn write_env(dir: &std::path::Path, name: &str, mode: u32) {
    let path = dir.join(format!("{name}.env"));
    std::fs::create_dir_all(path.parent().expect("fixture: env path has a parent"))
        .expect("fixture: the env dir must be creatable");
    std::fs::write(&path, "K=v").expect("fixture: the env file must be writable");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
        .expect("fixture: the env file mode must be settable");
}

#[test]
fn readiness_requires_the_named_env_file_with_mode_0600() {
    let tmp = temp_dir("ready");
    let envs = EnvFiles::at(&tmp);

    let missing = load_with(
        &yaml("    env_file: go-hello.env\n"),
        &tmp,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(missing.unconfigured().count(), 1);
    assert_eq!(
        EnvFiles::at(&tmp).inspect(&parse(&yaml("")).unwrap()[0]),
        Readiness::Ready
    );
    assert!(matches!(
        envs.inspect(&parse(&yaml("    env_file: go-hello.env\n")).unwrap()[0]),
        Readiness::MissingEnvFile { .. }
    ));

    write_env(&tmp, "go-hello", 0o644);
    let loose = load_with(
        &yaml("    env_file: go-hello.env\n"),
        &tmp,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(loose.unconfigured().count(), 1);

    write_env(&tmp, "go-hello", 0o600);
    let ready = load_with(
        &yaml("    env_file: go-hello.env\n"),
        &tmp,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(ready.deployed().count(), 1);
}

#[test]
fn readiness_failure_is_not_structural() {
    let tmp = temp_dir("soft");
    let state = load_with(
        &yaml("    env_file: go-hello.env\n"),
        &tmp,
        Limits::default(),
    )
    .expect("admitted");
    assert!(matches!(
        state.apps[0].readiness,
        Readiness::MissingEnvFile { .. }
    ));
}

#[test]
fn a_workload_without_an_env_file_is_ready() {
    let apps = parse(&yaml("")).expect("valid");
    let env = EnvFiles::at(std::env::temp_dir());
    assert!(
        matches!(env.inspect(&apps[0]), Readiness::Ready),
        "an app that declares no env_file must not be held back"
    );
}

#[test]
fn load_with_uses_the_given_budget() {
    let spec = format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8101\n    mem: 512MiB\n"
    );
    let tmp = temp_dir("budget");
    let tight = Limits {
        budget_mib: 128,
        ..Limits::default()
    };
    let err = load_with(&spec, &tmp, tight).expect_err("512 MiB cannot fit in 128");
    assert!(err.to_string().contains("memory budget"), "{err}");
    assert!(load_with(&spec, &tmp, Limits::default()).is_ok());
    assert_eq!(ENV_FILE_MODE, 0o600);
}
