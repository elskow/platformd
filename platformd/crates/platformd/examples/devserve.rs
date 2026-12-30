use platformd::auth::{Accounts, AuthState, Role, Sessions};
use platformd::context::Api;
use std::fmt::Write as _;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[path = "devserve/fixtures.rs"]
mod fixtures;
#[path = "devserve/stub.rs"]
mod stub;

use fixtures::APPS_YAML;

const API_PORT: u16 = 8811;
const CONSOLE_URL: &str = "http://127.0.0.1:8810";
const OWNER_PASSWORD: &str = "correct-horse-battery";

fn count_as_f32(n: u64) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "bounded synthetic history values for the dev console"
)]
fn wave_as_i64(sample: u64) -> i64 {
    ((count_as_f32(sample) * 0.35).sin() * 140_000.0) as i64
}

#[expect(
    clippy::too_many_lines,
    reason = "one linear seed-then-serve sequence: each fixture is seeded before the listener loop"
)]
fn main() {
    let port = std::env::var("PLATFORMD_API_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(API_PORT);
    let home = std::env::temp_dir().join("platformd-dev");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("dev home");
    std::fs::write(home.join("apps.yaml"), APPS_YAML).expect("apps.yaml");
    println!("seeded apps.yaml (store, ops, and one ungrouped app)");

    let now = platformd::unix_now();
    let state = serde_json::json!({
        "generation": 7,
        "workloads": {
            "shop-web": {"lifecycle": "running", "port": 8100, "kind": "web", "deployment": "store", "since": now - 3600},
            "shop-db": {"lifecycle": "running", "port": 5432, "kind": "service", "deployment": "store", "since": now - 3600},
            "billing": {"lifecycle": "failed", "port": 8101, "kind": "web", "deployment": "ops", "since": now - 120},
            "nightly": {"lifecycle": "stopped", "port": 8102, "kind": "job", "deployment": "ops", "since": now - 7200},
            "cache": {"lifecycle": "asleep", "port": 6379, "kind": "service", "since": now - 600},
            "prospectus-web": {"lifecycle": "running", "port": 8110, "kind": "web", "deployment": "prospectus", "since": now - 3000},
            "prospectus-db": {"lifecycle": "running", "port": 5442, "kind": "service", "deployment": "prospectus", "since": now - 3000},
            "atlas-web": {"lifecycle": "failed", "port": 8111, "kind": "web", "deployment": "atlas", "since": now - 200}
        },
        "backups": {"shop-db": now - 86_400},
        "stopped_deployments": []
    });
    std::fs::write(home.join("state.json"), state.to_string()).expect("state.json");
    println!("seeded state.json (running, failed, stopped, asleep)");

    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", OWNER_PASSWORD, now)
        .expect("bootstrap owner");
    auth.accounts
        .register("ops", "operator-operator-operator", Role::Operator, now)
        .expect("operator account");
    auth.accounts
        .register("watcher", "watcher-watcher-watch", Role::Viewer, now)
        .expect("viewer account");
    auth.audit.record(
        "owner",
        "failed sign in",
        Some("owner"),
        Some("wrong password"),
        now - 9000,
    );
    auth.audit.record(
        "owner",
        "created deployment",
        Some("store"),
        Some("shop-web, shop-db"),
        now - 3600,
    );
    auth.audit
        .record("owner", "saved secrets", Some("shop-db"), None, now - 400);
    auth.audit
        .record("ops", "retried app", Some("billing"), None, now - 90);
    println!("seeded users (owner, ops, watcher) and audit entries");
    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());

    let seeded = fixtures::seed(&home);
    println!("seeded project caches (ready, error, stale, pending) and a GitHub App");

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("devserve runtime");
    let stub_addr = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("bind github stub");
        let addr = listener.local_addr().expect("github stub addr");
        tokio::spawn(stub::serve(listener));
        addr
    });
    std::env::set_var("PLATFORMD_GITHUB_API", format!("http://{stub_addr}"));

    let config = format!(
        "# platformd devserve configuration (comments preserved by /admin/settings)\n[paths]\nstate = \"state.json\"\n[api]\npublic_url = \"https://platform.helmyl.com\"\n[dns]\nsuffix = \"helmyl.com\"\n[projects]\nnix_bin = \"{}\"\npodman_bin = \"{}\"\nbuild_timeout_secs = 30\n",
        seeded.nix_bin.display(),
        seeded.podman_bin.display(),
    );
    let config_path = home.join("config.toml");
    std::fs::write(&config_path, &config).expect("config.toml");
    let parsed_config = platformd::runtime::config::Config::parse(&config)
        .expect("devserve: seeded config must parse");

    let history_path = home.join(&parsed_config.paths.history);
    if let Some(parent) = history_path.parent() {
        std::fs::create_dir_all(parent).expect("history dir");
    }
    let mut history = String::new();
    for sample in 0..48u64 {
        let at = now - (48 - sample) * 300;
        let load =
            0.35 + (count_as_f32(sample) * 0.015) + ((count_as_f32(sample) * 0.45).sin() * 0.12);
        let wave = wave_as_i64(sample);
        let used_i64 = 1_900_000i64 + i64::try_from(sample).unwrap_or(0) * 14_000 + wave;
        let used = u64::try_from(used_i64.max(800_000)).unwrap_or(1_900_000);
        let requests = 18 + (sample * 3) + ((sample * 7) % 29);
        let _ = writeln!(
            history,
            "{at} {load:.2} {used} 4096000 {requests} {requests}"
        );
    }
    std::fs::write(&history_path, history).expect("history.tbl");
    println!("seeded history.tbl ({} samples)", 48);

    let api = Arc::new(Api::new_with_config_path(
        parsed_config,
        config_path,
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ));
    println!("seeded GitHub stub at http://{stub_addr}");

    platformd::runtime::envfiles::write(
        &api.env_root(),
        "shop-web",
        "DATABASE_URL=postgres://shop-db:5432/shop\nAPI_KEY=dev-only-key\n",
    )
    .expect("shop-web env");
    println!("seeded shop-web.env");

    platformd::runtime::envfiles::write(
        &api.env_root(),
        "prospectus-web",
        "STRIPE_KEY=dev-only-key\n",
    )
    .expect("prospectus-web env");
    println!("seeded prospectus-web.env (DATABASE_URL missing on purpose)");

    let backups_root = api.backups_root();
    let archives = backups_root.join("shop-db");
    std::fs::create_dir_all(&archives).expect("archives dir");
    std::fs::write(archives.join("shop-db-2026-11-30.tar.gz"), []).expect("archive 1");
    std::fs::write(archives.join("shop-db-2026-12-01.tar.gz"), []).expect("archive 2");
    println!("seeded 2 shop-db archives");

    let mut registries = platformd::runtime::registry_auth::File::default();
    registries.insert(
        "ghcr.io",
        platformd::runtime::registry_auth::basic_auth("dev-user", "dev-token"),
    );
    registries.insert(
        "registry.internal",
        platformd::runtime::registry_auth::basic_auth("mirror", "mirror-token"),
    );
    let registry_path = api.registry_auth_path();
    if let Some(parent) = registry_path.parent() {
        std::fs::create_dir_all(parent).expect("registry dir");
    }
    platformd::runtime::registry_auth::store(&registry_path, &registries).expect("auth.json");
    println!("seeded 2 registry credentials");
    println!();
    println!("platformd API at http://127.0.0.1:{port}");
    println!("start the console with `pnpm dev`, then open {CONSOLE_URL}");
    println!("sign in as owner / {OWNER_PASSWORD} (operator: ops, viewer: watcher)");
    println!(
        "home is wiped and reseeded on every start: {}",
        home.display()
    );
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .expect("bind dev server");
        platformd::server::serve_on(listener, api)
            .await
            .expect("dev server");
    });
}
