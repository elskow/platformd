use platformd::auth::{Accounts, AuthState, Role, Sessions};
use platformd::context::Api;
use platformd::handler::route;
use platformd::transport::Request;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const PORT: u16 = 8810;
const OWNER_PASSWORD: &str = "correct-horse-battery";

const APPS_YAML: &str = r"apps:
- name: shop-web
  kind: web
  profile: go
  image: example.com/shop/web:1@sha256:abababababababababababababababababababababababababababababababab
  port: 8100
  mem: 64MiB
  deployment: store
  health_path: /healthz
- name: shop-db
  kind: service
  health: tcp
  profile: generic
  image: example.com/shop/db:1@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd
  port: 5432
  mem: 128MiB
  deployment: store
  backup:
    hour: 3
    keep: 7
  volumes:
  - name: pgdata
    path: /var/lib/postgresql/data
- name: billing
  kind: web
  profile: go
  image: example.com/shop/billing:1@sha256:efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef
  port: 8101
  mem: 64MiB
  deployment: ops
  health_path: /healthz
- name: nightly
  kind: job
  health: none
  profile: generic
  image: example.com/shop/nightly:1@sha256:abababababababababababababababababababababababababababababababab
  port: 9002
  mem: 128MiB
  deployment: ops
- name: cache
  kind: service
  health: tcp
  profile: generic
  image: example.com/shop/cache:1@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd
  port: 6379
  mem: 128MiB
";

/// `f32` keeps 24 significand bits, so `u16` is the widest integer it holds exactly;
/// the seeded sample indices are far below `u16::MAX`.
fn count_as_f32(n: u64) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[expect(
    clippy::too_many_lines,
    reason = "one linear seed-then-serve sequence: each fixture is seeded before the listener loop"
)]
fn main() {
    let home = std::env::temp_dir().join("platformd-dev");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("dev home");
    std::fs::write(home.join("apps.yaml"), APPS_YAML).expect("apps.yaml");
    println!("seeded apps.yaml (store, ops, and one ungrouped app)");

    let now = platformd::unix_now();
    std::fs::write(
        home.join("state.json"),
        format!(
            "{{\"generation\":7,\"workloads\":{{\
             \"shop-web\":{{\"lifecycle\":\"running\",\"port\":8100,\"kind\":\"web\",\"deployment\":\"store\",\"since\":{}}},\
             \"shop-db\":{{\"lifecycle\":\"running\",\"port\":5432,\"kind\":\"service\",\"deployment\":\"store\",\"since\":{}}},\
             \"billing\":{{\"lifecycle\":\"failed\",\"port\":8101,\"kind\":\"web\",\"deployment\":\"ops\",\"since\":{}}},\
             \"nightly\":{{\"lifecycle\":\"stopped\",\"port\":8102,\"kind\":\"job\",\"deployment\":\"ops\",\"since\":{}}},\
             \"cache\":{{\"lifecycle\":\"asleep\",\"port\":6379,\"kind\":\"service\",\"since\":{}}}}},\
             \"backups\":{{\"shop-db\":{}}},\"stopped_deployments\":[]}}",
            now - 3600,
            now - 3600,
            now - 120,
            now - 7200,
            now - 600,
            now - 86400
        ),
    )
    .expect("state.json");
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

    let api = Arc::new(Api::new(
        platformd::runtime::config::Config::parse(
            "[paths]\nstate = \"state.json\"\n[dns]\nsuffix = \"helmyl.com\"\n",
        )
        .expect("devserve: seeded config must parse"),
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ));

    let history_path = api.home.join(&api.config.paths.history);
    if let Some(parent) = history_path.parent() {
        std::fs::create_dir_all(parent).expect("history dir");
    }
    let mut history = String::new();
    for sample in 0..48u64 {
        let at = now - (48 - sample) * 300;
        let load = 0.2 + (count_as_f32(sample) * 0.01);
        let used = 900_000 + sample * 12_000;
        let requests = 40 + (sample * sample) / 8;
        let _ = writeln!(
            history,
            "{at} {load:.2} {used} 4096000 {requests} {requests}"
        );
    }
    std::fs::write(&history_path, history).expect("history.tbl");
    println!("seeded history.tbl ({} samples)", 48);

    platformd::runtime::envfiles::write(
        &api.env_root(),
        "shop-web",
        "DATABASE_URL=postgres://shop-db:5432/shop\nAPI_KEY=dev-only-key\n",
    )
    .expect("shop-web env");
    println!("seeded shop-web.env");

    let backups_root = api.home.join(&api.config.paths.backups);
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
    let registry_path = api.home.join(&api.config.paths.registry_auth);
    if let Some(parent) = registry_path.parent() {
        std::fs::create_dir_all(parent).expect("registry dir");
    }
    platformd::runtime::registry_auth::store(&registry_path, &registries).expect("auth.json");
    println!("seeded 2 registry credentials");
    println!();
    println!("platformd dev console at http://127.0.0.1:{PORT}");
    println!("sign in as owner / {OWNER_PASSWORD} (operator: ops, viewer: watcher)");
    println!(
        "home is wiped and reseeded on every start: {}",
        home.display()
    );
    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("bind dev server");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let api = Arc::clone(&api);
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("GET").to_string();
            let raw = parts.next().unwrap_or("/").to_string();
            let (path, qs) = raw
                .split_once('?')
                .map(|(p, q)| (p.to_string(), q.to_string()))
                .unwrap_or((raw.clone(), String::new()));
            let mut query = BTreeMap::new();
            for pair in qs.split('&').filter(|p| !p.is_empty()) {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                query.insert(k.to_string(), v.to_string());
            }
            let mut headers = BTreeMap::new();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 {
                    break;
                }
                if h.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
            let len: usize = headers
                .get("content-length")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let mut body = vec![0u8; len];
            if len > 0 {
                let _ = reader.read_exact(&mut body);
            }
            let request = Request {
                method,
                path,
                query,
                headers,
                body: String::from_utf8_lossy(&body).to_string(),
                client_ip: None,
            };
            let r = route(&request, &api);
            let mut head = format!(
                "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
                r.status,
                r.content_type,
                r.body.len()
            );
            for (k, v) in &r.headers {
                let _ = write!(head, "{k}: {v}\r\n");
            }
            head.push_str("Connection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(r.body.as_bytes());
        });
    }
}
