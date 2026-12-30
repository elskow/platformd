use platformd::runtime::config::Config;
use std::path::Path;

#[test]
fn an_empty_config_gets_sane_defaults() {
    let config = Config::parse("").expect("an empty file is a valid config");
    assert!(config.manage_systemd, "managing units is the whole point");
    assert_eq!(config.spec.poll_interval_secs, 120);
    assert_eq!(config.spec.path, "apps.yaml");
    assert_eq!(config.paths.env_files, Path::new(".config/apps"));
    assert_eq!(
        config.policy.refresh.watched.get(),
        std::time::Duration::from_secs(5)
    );
    assert_eq!(
        config.paths.state,
        Path::new(".local/state/platformd/state.json")
    );
    assert_eq!(
        config.paths.snapshot,
        Path::new("/var/www/snapshot/status.json")
    );
    assert_eq!(config.paths.api_bind, "127.0.0.1:8200");
}

#[test]
fn configured_spec_and_env_paths_are_kept() {
    let config = Config::parse(
        "[spec]\npath = \"spec/fleet.yaml\"\n[paths]\nenv_files = \"/srv/platformd/envs\"\n",
    )
    .expect("valid");
    assert_eq!(config.spec.path, "spec/fleet.yaml");
    assert_eq!(config.paths.env_files, Path::new("/srv/platformd/envs"));
}

#[test]
fn manage_systemd_can_be_turned_off_explicitly() {
    let config = Config::parse("manage_systemd = false").expect("valid");
    assert!(!config.manage_systemd);
}

#[test]
fn a_partial_section_keeps_the_defaults_for_its_other_keys() {
    let config = Config::parse("[paths]\nsnapshot = \"/tmp/status.json\"\n").expect("valid");
    assert_eq!(config.paths.snapshot, Path::new("/tmp/status.json"));
    assert_eq!(
        config.paths.ports_tbl,
        Path::new(".local/state/platformd/ports.tbl"),
        "one key set must not zero the rest"
    );
    assert_eq!(
        config.policy.refresh.watched.get(),
        std::time::Duration::from_secs(5)
    );
}

#[test]
fn a_pre_policy_config_points_at_its_new_key() {
    let error = Config::parse("budget_mib = 512\n").expect_err("the key moved");
    assert!(error.to_string().contains("[policy.fleet]"), "{error}");
    let error = Config::parse("[paths]\nstatus_interval_secs = 5\n").expect_err("the key moved");
    assert!(error.to_string().contains("[policy.refresh]"), "{error}");
}

#[test]
fn a_wrong_value_type_is_rejected_rather_than_coerced() {
    let error = Config::parse("manage_systemd = \"yes\"").expect_err("a string is not a bool");
    assert!(error.to_string().contains("invalid config"), "{error}");
}

#[test]
fn every_path_default_is_absolute_or_home_relative() {
    let paths = Config::default().paths;
    assert!(paths.snapshot.is_absolute(), "served from /var/www");
    assert!(paths.helper_socket.is_absolute(), "lives in /run");
    assert!(!paths.state.is_absolute(), "state follows $HOME");
    assert!(!paths.history.is_absolute());
}

#[test]
fn an_unknown_key_is_rejected() {
    let error = Config::parse("manag_smsd = true").expect_err("a typo must fail");
    assert!(error.to_string().contains("invalid config"), "{error}");
}

#[test]
fn the_example_file_parses_and_matches_the_defaults() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("platformd.toml.example");
    let raw = std::fs::read_to_string(&path).expect("example config is shipped");
    let parsed = Config::parse(&raw).expect("the documented example must be valid");
    let defaults = Config::default();
    assert_eq!(parsed.manage_systemd, defaults.manage_systemd);
    assert_eq!(parsed.spec, defaults.spec);
    assert_eq!(parsed.paths, defaults.paths);
    assert_eq!(parsed.api, defaults.api);
    assert_eq!(parsed.dns, defaults.dns);
    assert_eq!(parsed.projects, defaults.projects);
    assert_eq!(parsed.retention, defaults.retention);
}

#[test]
fn build_and_retention_defaults_and_public_url_validation() {
    let config = Config::parse("").expect("empty config");
    assert_eq!(config.projects.build_timeout_secs, 900);
    assert_eq!(config.projects.max_build_log_bytes, 1_048_576);
    assert_eq!(config.projects.podman_bin, "podman");
    assert_eq!(config.projects.build_max_jobs, 1);
    assert_eq!(config.projects.build_cores, 2);
    assert_eq!(config.projects.build_mem_mib, 1024);
    assert_eq!(config.projects.build_cpu_percent, 150);
    assert!(!config.projects.allow_ifd);
    assert!(config.retention.nix);
    assert_eq!(config.retention.nix_gc_interval_secs, 86_400);
    assert_eq!(config.retention.nix_gc_max_mib, 0);
    assert_eq!(config.api.public_url, None);

    let trimmed = Config::parse("[api]\npublic_url = \"  https://platform.example.com///  \"\n")
        .expect("valid url");
    assert_eq!(
        trimmed.api.public_url.as_deref(),
        Some("https://platform.example.com")
    );

    for bad in [
        "",
        "platform.example.com",
        "ftp://platform.example.com",
        "https://platform.example.com/has space",
    ] {
        let error = Config::parse(&format!("[api]\npublic_url = \"{bad}\"\n"))
            .expect_err("bad url must fail");
        assert!(
            error
                .to_string()
                .contains("api.public_url must be an http(s) URL"),
            "{error}"
        );
    }
}
