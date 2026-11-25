use platform_core::{
    load, parse, EnvFiles, Mem, Name, Port, Profile, Readiness, Violation, BUDGET_LIMIT_MIB,
    PER_WORKLOAD_OVERHEAD_MIB,
};
use std::os::unix::fs::PermissionsExt;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(extra: &str) -> String {
    format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8101\n{extra}"
    )
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn env_files(dir: &std::path::Path) -> EnvFiles {
    let path = dir.join("envs");
    std::fs::create_dir_all(&path).unwrap();
    EnvFiles::at(path)
}

fn write_env(dir: &std::path::Path, name: &str, mode: u32) {
    let path = dir.join("envs").join(format!("{name}.env"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "K=v").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn parses_minimal_spec_with_defaults() {
    let app = parse(&yaml("")).expect("valid").remove(0);
    assert_eq!(app.port.get(), 8101);
    assert_eq!(app.mem.mib_value(), 64);
    assert_eq!(app.cpu, 0.25);
    assert_eq!(app.idle_timeout.secs_value(), 600);
    assert_eq!(app.cold_start_budget.secs_value(), 15);
    assert_eq!(app.health_path, "/healthz");
    assert_eq!(app.port.container(), 9101);
}

#[test]
fn rejects_invalid_names() {
    for name in ["Go-hello", "go-hello-", "-go", "ab", "9go", "go_1"] {
        let doc = yaml("").replace("go-hello", name);
        assert!(parse(&doc).is_err(), "{name} should be rejected");
    }
    let long = format!("{}x", "a".repeat(32));
    assert!(parse(&yaml("").replace("go-hello", &long)).is_err());
}

#[test]
fn rejects_unpinned_images_and_out_of_range_ports() {
    assert!(parse(&yaml("").replace(DIGEST, "latest")).is_err());
    assert!(parse(&yaml("").replace("sha256:", "sha512:")).is_err());
    assert!(Port::new(8099).is_err());
    assert!(Port::new(8200).is_err());
    assert_eq!(Port::new(8101).unwrap().container(), 9101);
}

#[test]
fn budget_admits_the_measured_number_of_floor_workloads() {
    let tmp = temp_dir("budget");
    let floor_apps = |count: usize| {
        let mut document = String::from("apps:\n");
        for index in 0..count {
            document.push_str(&format!(
                "  - name: app-{index}\n    profile: go\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {}\n",
                8100 + index
            ));
        }
        document
    };

    let fits = (BUDGET_LIMIT_MIB / (64 + PER_WORKLOAD_OVERHEAD_MIB)) as usize;
    assert_eq!(
        fits, 16,
        "1536 MiB / (64 MiB floor + 32 MiB overhead) admits 16 workloads"
    );

    let accepted = load(&floor_apps(fits), &env_files(&tmp)).expect("budget admits these");
    assert_eq!(accepted.apps.len(), fits);

    let err = load(&floor_apps(fits + 1), &env_files(&tmp)).unwrap_err();
    assert!(err.to_string().contains("memory budget"), "{err}");
}

#[test]
fn rejects_duplicate_names_and_ports() {
    let tmp = temp_dir("dups");
    let same_name = format!(
        "{}{}",
        yaml(""),
        "  - name: go-hello\n    profile: go\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 8102\n"
    );
    let err = load(&same_name, &env_files(&tmp)).unwrap_err();
    assert!(err.to_string().contains("duplicate name"), "{err}");

    let same_port = format!(
        "{}{}",
        yaml(""),
        "  - name: other-app\n    profile: go\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 8101\n"
    );
    let err = load(&same_port, &env_files(&tmp)).unwrap_err();
    assert!(err.to_string().contains("duplicate port"), "{err}");
}

#[test]
fn rejects_per_app_rule_violations() {
    let tmp = temp_dir("rules");
    for extra in [
        "    mem: 32MiB\n",
        "    cpu: 0\n",
        "    cpu: 5\n",
        "    idle_timeout: 30s\n",
        "    idle_timeout: 25h\n",
        "    cold_start_budget: 3s\n",
        "    cold_start_budget: 51s\n",
        "    health_path: healthz\n",
        "    env: { API_TOKEN: x }\n",
        "    volumes: [{ name: '', path: /data }]\n",
        "    volumes: [{ name: data, path: data }]\n",
        "    volumes: [{ name: data, path: /run/x }]\n",
        "    backup: { hour: 24, keep: 7 }\n",
        "    backup: { hour: 3, keep: 0 }\n",
    ] {
        let err = load(&yaml(extra), &env_files(&tmp)).unwrap_err();
        assert!(
            matches!(err, platform_core::LoadError::Violation(_)),
            "{extra:?} should violate a rule, got {err}"
        );
    }
}

#[test]
fn rejects_unknown_keys_and_oversized_documents() {
    assert!(parse(&yaml("    nope: 1\n")).is_err());
    let mut huge = yaml("");
    huge.push_str(&"x".repeat(64 * 1024));
    assert!(parse(&huge).is_err());
}

#[test]
fn readiness_requires_the_named_env_file_with_mode_0600() {
    let tmp = temp_dir("ready");
    let envs = env_files(&tmp);

    let missing = load(&yaml("    env_file: go-hello.env\n"), &envs).unwrap();
    assert_eq!(missing.unconfigured().count(), 1);

    write_env(&tmp, "go-hello", 0o644);
    let loose = load(&yaml("    env_file: go-hello.env\n"), &envs).unwrap();
    assert_eq!(loose.unconfigured().count(), 1);

    write_env(&tmp, "go-hello", 0o600);
    let ready = load(&yaml("    env_file: go-hello.env\n"), &envs).unwrap();
    assert_eq!(ready.routed().count(), 1);
}

#[test]
fn readiness_failure_is_not_structural() {
    let tmp = temp_dir("soft");
    let state = load(&yaml("    env_file: go-hello.env\n"), &env_files(&tmp)).expect("admitted");
    assert!(matches!(
        state.apps[0].readiness,
        Readiness::MissingEnvFile { .. }
    ));
}

#[test]
fn value_types_enforce_their_invariants() {
    assert!(Name::new("go-hello").is_ok());
    assert!(Name::new("Go").is_err());
    assert_eq!(Mem::parse("1GiB").unwrap().mib_value(), 1024);
    assert!(Mem::parse("64").is_err());
    assert_eq!(Profile::Jvm.mem_floor_mib(), 512);
    assert!(matches!(
        Violation::DuplicatePort(8101).to_string().as_str(),
        "duplicate port 8101 (V3)"
    ));
}
