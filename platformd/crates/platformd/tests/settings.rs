mod support;

use platformd::auth::{Accounts, AuthState, LoginOutcome, Role, Sessions};
use platformd::context::Api;
use platformd::runtime::config::Config;
use platformd::runtime::settings::{patch_toml, validate_and_normalize, RuntimeSettings};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn unique_home(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "platformd-settings-{tag}-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("home");
    path
}

fn make_api(home: &std::path::Path, config_path: &std::path::Path, raw_config: &str) -> Arc<Api> {
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    if !config_path.exists() {
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent).expect("config parent");
        }
        std::fs::write(config_path, raw_config).expect("write config.toml");
    }
    let config = Config::parse(raw_config).expect("config parses");
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    let now = platformd::unix_now();
    auth.bootstrap_owner("owner", "correct-horse-battery", now)
        .expect("owner");
    auth.accounts
        .register("ops", "operator-operator-operator", Role::Operator, now)
        .expect("ops");
    auth.accounts
        .register("viewer", "viewer-viewer-viewer-pw", Role::Viewer, now)
        .expect("viewer");
    Arc::new(Api::new_with_config_path(
        config,
        config_path.to_path_buf(),
        home.to_path_buf(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ))
}

fn sign_in_as(api: &Api, username: &str, password: &str) -> (String, String) {
    let mut auth = api.auth.write().expect("auth write");
    let now = platformd::unix_now();
    let id = match auth.login(username, password, now).expect("login") {
        LoginOutcome::Session(id) => id,
        other => panic!("expected session for {username}, got {other:?}"),
    };
    let csrf = auth.issue_csrf(&id, now);
    (id, csrf)
}

fn get_json(api: &Arc<Api>, path: &str, session: &str) -> serde_json::Value {
    let res = support::call(
        api,
        support::with_cookie(support::request("GET", path), session),
    );
    assert_eq!(res.status, 200, "{path}: {}", res.body);
    serde_json::from_str(&res.body).expect("json")
}

#[test]
fn patch_toml_preserves_comments_host_keys_and_syncs_policy_projects() {
    let initial = "# header comment\nmanage_systemd = false\n[paths]\napi_bind = \"127.0.0.1:9000\"\n[policy.projects]\nmib = 256\napps = 4\n[projects]\n# custom nix path\nnix_bin = \"/custom/nix\"\npodman_bin = \"/custom/podman\"\n";
    let mut settings = RuntimeSettings::from_config(&Config::default());
    settings.dns.suffix = "Example.COM.".into();
    settings.api.public_url = Some(" https://app.example.com/ ".into());
    settings.fleet.default_quota_mib = 512;
    settings.fleet.default_quota_apps = 6;
    settings.projects.build_cores = 4;
    settings.projects.allow_ifd = true;
    validate_and_normalize(&mut settings).expect("valid");
    let (rendered, parsed) = patch_toml(initial, &settings).expect("patched");

    assert!(rendered.contains("# header comment"), "{rendered}");
    assert!(rendered.contains("# custom nix path"), "{rendered}");
    assert!(rendered.contains("nix_bin = \"/custom/nix\""), "{rendered}");
    assert!(
        rendered.contains("podman_bin = \"/custom/podman\""),
        "{rendered}"
    );
    assert_eq!(parsed.dns.suffix, "example.com");
    assert_eq!(
        parsed.api.public_url.as_deref(),
        Some("https://app.example.com")
    );
    assert_eq!(parsed.policy.projects.mib, 512);
    assert_eq!(parsed.policy.projects.apps, 6);
    assert_eq!(parsed.projects.build_cores, 4);
    assert!(parsed.projects.allow_ifd);
    assert_eq!(parsed.paths.api_bind, "127.0.0.1:9000");
}

#[test]
fn validate_rejects_bad_bounds_and_url() {
    let mut settings = RuntimeSettings::from_config(&Config::default());
    settings.api.public_url = Some("ftp://bad".into());
    settings.fleet.default_quota_mib = settings.fleet.budget_mib + 1;
    settings.projects.build_mem_mib = 64;
    let errors = validate_and_normalize(&mut settings).expect_err("invalid");
    assert!(errors.contains_key("api.public_url"));
    assert!(errors.contains_key("fleet.default_quota_mib"));
    assert!(errors.contains_key("projects.build_mem_mib"));
}

#[test]
fn settings_api_enforces_owner_role_and_csrf() {
    let home = unique_home("rbac");
    let cfg_path = home.join("config.toml");
    let api = make_api(
        &home,
        &cfg_path,
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n",
    );

    let anon = support::call(&api, support::request("GET", "/api/settings"));
    assert_eq!(anon.status, 401);

    let (viewer, viewer_csrf) = sign_in_as(&api, "viewer", "viewer-viewer-viewer-pw");
    assert_eq!(
        support::call(
            &api,
            support::with_cookie(support::request("GET", "/api/settings"), &viewer)
        )
        .status,
        403
    );
    let body = serde_json::to_string(&RuntimeSettings::from_config(&api.config())).expect("json");
    assert_eq!(
        support::call(
            &api,
            support::json_request("PUT", "/api/settings", &body, &viewer, &viewer_csrf)
        )
        .status,
        403
    );

    let (ops, ops_csrf) = sign_in_as(&api, "ops", "operator-operator-operator");
    assert_eq!(
        support::call(
            &api,
            support::with_cookie(support::request("GET", "/api/settings"), &ops)
        )
        .status,
        403
    );
    assert_eq!(
        support::call(
            &api,
            support::json_request("PUT", "/api/settings", &body, &ops, &ops_csrf)
        )
        .status,
        403
    );

    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");
    assert_eq!(
        support::call(
            &api,
            support::json_request("PUT", "/api/settings", &body, &owner, "")
        )
        .status,
        403
    );
    let ok = support::call(
        &api,
        support::json_request("PUT", "/api/settings", &body, &owner, &csrf),
    );
    assert_eq!(ok.status, 200, "{}", ok.body);
}

#[test]
fn live_reload_updates_routes_webhook_auth_fleet_and_audit() {
    let home = unique_home("live");
    let cfg_path = home.join("config.toml");
    std::fs::write(
        home.join("apps.yaml"),
        "apps:\n- name: hello\n  image: ghcr.io/acme/hello@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8100\n  mem: 64MiB\nroutes:\n- name: hello\n",
    )
    .expect("apps.yaml");
    let raw_cfg = "# keep this comment\nmanage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n[dns]\nsuffix = \"old.example\"\n[projects]\nnix_bin = \"/host/nix\"\npodman_bin = \"/host/podman\"\n";
    let api = make_api(&home, &cfg_path, raw_cfg);
    let reconcile = platformd::reconcile::Reconcile::for_api(&api);
    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");

    let mut next = RuntimeSettings::from_config(&api.config());
    next.dns.suffix = "new.example".into();
    next.api.public_url = Some("https://plat.new.example/".into());
    next.api.allow_registration = true;
    next.api.session_ttl_secs = Some(86_400);
    next.fleet.budget_mib = 2048;
    next.projects.allow_ifd = true;
    next.projects.build_cores = 4;

    let res = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&next).expect("json"),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(res.status, 200, "{}", res.body);
    let saved_body: serde_json::Value = serde_json::from_str(&res.body).expect("json");
    assert_eq!(saved_body["reconcile_triggered"], true);

    let on_disk = std::fs::read_to_string(&cfg_path).expect("read config.toml");
    assert!(on_disk.contains("# keep this comment"), "{on_disk}");
    assert!(on_disk.contains("nix_bin = \"/host/nix\""), "{on_disk}");
    assert!(
        on_disk.contains("podman_bin = \"/host/podman\""),
        "{on_disk}"
    );
    assert!(on_disk.contains("suffix = \"new.example\""), "{on_disk}");

    assert_eq!(api.session_ttl_secs(), 86_400);
    assert!(api.config().projects.allow_ifd);
    assert_eq!(api.config().projects.build_cores, 4);
    let report = reconcile.tick().expect("reconcile tick with live config");
    assert_eq!(report.routes, 1);
    let auth_mode = support::call(&api, support::request("GET", "/api/auth/mode"));
    assert_eq!(auth_mode.status, 200);
    let gh = get_json(&api, "/api/github/settings", &owner);
    assert_eq!(
        gh["webhook_url"],
        "https://plat.new.example/api/github/webhook"
    );
    let apps = get_json(&api, "/api/apps", &owner);
    assert_eq!(apps["ungrouped"][0]["url"], "https://hello.new.example");
    let audit = get_json(&api, "/api/audit", &owner);
    assert!(
        audit["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .any(|entry| entry["action"] == "updated settings"),
        "{audit}"
    );
}

#[test]
fn invalid_and_under_budget_settings_fail_without_touching_disk() {
    let home = unique_home("budget");
    let cfg_path = home.join("config.toml");
    std::fs::write(
        home.join("apps.yaml"),
        "apps:\n- name: big\n  image: ghcr.io/acme/big@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8100\n  mem: 256MiB\n",
    )
    .expect("apps.yaml");
    let raw_cfg = "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[policy.fleet]\nbudget_mib = 1024\nmax_apps = 10\n";
    let api = make_api(&home, &cfg_path, raw_cfg);
    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");

    let mut bad = RuntimeSettings::from_config(&api.config());
    bad.api.public_url = Some("not-a-url".into());
    let res = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&bad).unwrap(),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(res.status, 400, "{}", res.body);
    assert_eq!(std::fs::read_to_string(&cfg_path).unwrap(), raw_cfg);

    let mut too_small = RuntimeSettings::from_config(&api.config());
    too_small.fleet.budget_mib = 128;
    too_small.fleet.default_quota_mib = 64;
    let res = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&too_small).unwrap(),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(res.status, 400, "{}", res.body);
    assert_eq!(api.config().policy.fleet.budget_mib, 1024);
    assert_eq!(std::fs::read_to_string(&cfg_path).unwrap(), raw_cfg);
}

#[cfg(unix)]
#[test]
fn readonly_config_and_readonly_symlink_return_409() {
    use std::os::unix::fs::PermissionsExt;

    let home = unique_home("readonly");
    let real_cfg = home.join("real-config.toml");
    let raw_cfg = "manage_systemd = false\n[paths]\nstate = \"state.json\"\n";
    std::fs::write(&real_cfg, raw_cfg).expect("write");
    let mut perms = std::fs::metadata(&real_cfg).expect("stat").permissions();
    perms.set_mode(0o444);
    std::fs::set_permissions(&real_cfg, perms).expect("chmod");

    let link_cfg = home.join("config.toml");
    std::os::unix::fs::symlink(&real_cfg, &link_cfg).expect("symlink");

    let api = make_api(&home, &link_cfg, raw_cfg);
    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");
    let fetched = get_json(&api, "/api/settings", &owner);
    assert_eq!(fetched["host"]["config_writable"], false);

    let mut next = RuntimeSettings::from_config(&api.config());
    next.dns.suffix = "blocked.example".into();
    let res = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&next).unwrap(),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(res.status, 409, "{}", res.body);
    assert_eq!(api.config().dns.suffix, "");
}

#[cfg(unix)]
fn timeout_is_available() -> bool {
    std::process::Command::new("timeout")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(unix)]
#[test]
fn nix_gc_trigger_runs_and_persists_status_and_audit() {
    use std::os::unix::fs::PermissionsExt;

    if !timeout_is_available() {
        eprintln!("skipping nix gc trigger: timeout is not installed");
        return;
    }
    let home = unique_home("gc");
    let fake_nix = home.join("fake-nix.sh");
    std::fs::write(
        &fake_nix,
        "#!/bin/sh\nif [ \"$1\" = \"store\" ]; then exit 0; fi\nexit 1\n",
    )
    .expect("fake nix");
    let mut perms = std::fs::metadata(&fake_nix).expect("stat").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&fake_nix, perms).expect("chmod");

    let cfg_path = home.join("config.toml");
    let raw_cfg = format!(
        "manage_systemd = false\n[paths]\nstate = \"state.json\"\n[projects]\nnix_bin = \"{}\"\n",
        fake_nix.display()
    );
    let api = make_api(&home, &cfg_path, &raw_cfg);
    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");

    let res = support::call(
        &api,
        support::json_request("POST", "/api/settings/nix-gc", "{}", &owner, &csrf),
    );
    assert_eq!(res.status, 202, "{}", res.body);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut last_status = serde_json::Value::Null;
    while Instant::now() < deadline {
        let state = get_json(&api, "/api/settings", &owner);
        last_status = state["nix_gc"].clone();
        if last_status["last"]["status"] == "collected" {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(last_status["last"]["status"], "collected", "{last_status}");
    let audit = get_json(&api, "/api/audit", &owner);
    assert!(
        audit["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .any(|entry| entry["action"] == "triggered nix gc"),
        "{audit}"
    );
}

#[test]
fn disabling_enforce_limits_and_scale_to_zero_round_trips_and_skips_fit_check() {
    let home = unique_home("uncapped");
    let cfg_path = home.join("config.toml");
    let spec_path = home.join("apps.yaml");
    std::fs::write(
        &spec_path,
        "apps:\n  - name: big-web\n    image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    mem: 512MiB\n",
    )
    .expect("spec");
    let raw_cfg = format!(
        "manage_systemd = false\n[spec]\npath = \"{}\"\n[paths]\nstate = \"state.json\"\n",
        spec_path.display()
    );
    let api = make_api(&home, &cfg_path, &raw_cfg);
    let (owner, csrf) = sign_in_as(&api, "owner", "correct-horse-battery");

    let mut payload = RuntimeSettings::from_config(&api.config());
    payload.fleet.budget_mib = 128;
    payload.fleet.default_quota_mib = 128;
    payload.fleet.enforce_limits = true;
    let rejected = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&payload).expect("json"),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(rejected.status, 400, "{}", rejected.body);
    assert!(
        rejected.body.contains("exceeds the proposed fleet limits"),
        "{}",
        rejected.body
    );

    payload.fleet.default_quota_mib = 256;
    payload.fleet.enforce_limits = false;
    payload.fleet.scale_to_zero = false;
    let accepted = support::call(
        &api,
        support::json_request(
            "PUT",
            "/api/settings",
            &serde_json::to_string(&payload).expect("json"),
            &owner,
            &csrf,
        ),
    );
    assert_eq!(accepted.status, 200, "{}", accepted.body);
    let body: serde_json::Value = serde_json::from_str(&accepted.body).expect("json");
    assert_eq!(body["settings"]["fleet"]["enforce_limits"], false);
    assert_eq!(body["settings"]["fleet"]["scale_to_zero"], false);
    assert_eq!(body["reconcile_triggered"], true);

    let reparsed = Config::load(&cfg_path).expect("reload config");
    assert!(!reparsed.policy.fleet.enforce_limits);
    assert!(!reparsed.policy.sleep.enabled);
}
