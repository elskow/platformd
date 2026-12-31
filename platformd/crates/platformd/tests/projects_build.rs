mod support;

use axum::extract::{Request, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use platform_domain::Name;
use platformd::auth::{Accounts, AuthState, Role, Sessions};
use platformd::runtime::config::Config;
use platformd::runtime::projects::{BuildState, Github, GithubSettings, NixGcStatus, Projects};
use platformd::runtime::Dirs;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const NEXT_SHA: &str = "fedcba9876543210fedcba9876543210fedcba98";
const TOKEN: &str = "ghs_secret_build_token";
const IMAGE_HEX: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

const APPS: &str = "apps: []
projects:
  - name: prospectus
    repo: acme/repo
    branch: main
    path: deploy
";

const TEST_KEY: &str = r"-----BEGIN PRIVATE KEY-----
MIIEvAIBADANBgkqhkiG9w0BAQEFAASCBKYwggSiAgEAAoIBAQCxbEPoaLr0QHyK
7FlejTo8fQz/FOkJH2ETr1O+AYPnk6+y4rmdiu69J0eJ4cFDUvfWLf15T8ouJmSL
eZOQgVb1NBn9GEYGQ8f4r1eVEveso6czau6WA8BqMGfv3G0EOtoeQ4qDKKANW61d
LkZUWOunACEzHMDPrWbVBfE0pc9e50gxPIP7pEV13LbH/mj39E9RRdFaQ3zuYPvt
0c1hPbliJz3yk5G6eh/UOVxkLe3qU21zOo7bMV0DoBDW8gWOabzJj6cQgOgkuqDc
SUbYNCRs6si04EbOd2lm0d9TjEjh8zYRVHigWe6EN47fMHKuThy0adkAReKVXvdu
l/ATe28TAgMBAAECggEAGAwciCY/G1aXisd4tXVe106mXExxPr30t75OaLURM79d
/lj3NNXdKzYPtC3XtqWgLHS/TkSfmpxe3v3zdOU9lq52d0oQSPkW5CtKgPdj1Q+5
XHa52mCtIQy+iabOqoFviXqODjOLaJlsaJzFBi78gai61zqmcioxLd5IUGJzi4vY
d/xjqBTJzBftN6MzT2GwW56+ubun3/Z4FMEp+d6WUDT/y8jnlPrRXZmBzRtpQojg
qWHXXNzmcUCw67kmGJ87cZd44eowcWmvk41ejhT7PypNJ28xxvhwtNP9Gq3jr4JE
0BkFMVxz5XTpyN5L0gzb1WhpRJOT9oYklo7t+M57wQKBgQD0n2PBrroHCBncQpKl
IR2ubJBetIi4eZq46A64dpKI14UySJJhh071morxdpvcwGI4rJx/Jcgs7qW30YXt
yWZjutNK3Qb8zTPyTsNPCnl3M5BF/tdlDwLm+Hw2TEDZQdSugzmTMaN/UFgyXJR7
m2r26yJdf9A+6jGUop4/1mC7BwKBgQC5rMJdzPDMlTbddEVAzlE3whLVnw0vaMGS
jNXLNAxALXey88Obs9ReKpyuhb6cyh7rPQ3JCl181dQ+Em2AKbES8XKCW4FiDda8
KKAdSSGfWQLZgX69mkVUoMTjjXjTr+7oyKc7hFaF5XVTMq3QVFjfK0yXy0CYO9UR
bURWLHPMlQKBgDNtdvl3FGD6EQW/cTkKF0VeSZO/fKbb2e1ZzA53zyK5vKTvoOak
HbOAxAkzmFz2jS/BCj2o4cagfXKBuBhfqQj6dAVfJmLreSpN6L2rRBINYx10EDCM
0V1hjCuWKGQEdQQjTm1lmCvh5kjgMc8yw3AZyuXBQzSW48mNzps5JKjtAoGABbP9
wF3UI6SNq92vZt8vdXP7mh4pjIQ+Nd8njfdKTQpYe+Gq53RtmHrclyu6gBxhOL6G
Vt9/oZ77xvBP9rjRHJDYAJMI9VcRenQQ/vVJGBjm0oF8wBwl9wR9J7QnuvDTeMj5
AgX9ll1G7khHOHfuxuQQlTUEBekIkWF20OLKp8UCgYBvXAFPjFVzZOX8SkUpWdh4
IczOS5iGPgCmju54S3xJuEXOUIoWk2rfPtQQKWhZ9wu7FeAJWg6KhCPVinpkHg48
78laAoi4p1TtI1pQxY38G09xTIeGBlyZ+ZGc8q6f6uwLCjDNKnmEQruGKfb1m/89
vPaUkcnycy7My6F/xI3gqA==
-----END PRIVATE KEY-----
";

struct Fixture {
    home: PathBuf,
    config: Config,
    dirs: Dirs,
    base: String,
    commit: Arc<Mutex<String>>,
}

impl Fixture {
    fn projects(&self) -> Arc<Projects> {
        Projects::start_with(
            &self.config,
            &self.dirs,
            Arc::new(AtomicBool::new(false)),
            Github::with_api_base(&self.base),
        )
    }

    fn projects_root(&self) -> PathBuf {
        self.home.join(".local/state/platformd/projects")
    }

    fn cache_path(&self) -> PathBuf {
        self.projects_root().join("prospectus.json")
    }

    fn cache_json(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.cache_path()).expect("cache"))
            .expect("cache json")
    }

    fn nix_log(&self) -> String {
        std::fs::read_to_string(self.home.join("nix.log")).unwrap_or_default()
    }

    fn podman_log(&self) -> String {
        std::fs::read_to_string(self.home.join("podman.log")).unwrap_or_default()
    }

    fn clear_logs(&self) {
        let _ = std::fs::remove_file(self.home.join("nix.log"));
        let _ = std::fs::remove_file(self.home.join("podman.log"));
    }

    fn set_commit(&self, sha: &str) {
        *self.commit.lock().expect("commit") = sha.to_string();
    }
}

async fn fixture(timeout_secs: u64) -> Fixture {
    fixture_with_contract(timeout_secs, &contract_json()).await
}

async fn fixture_with_contract(timeout_secs: u64, contract: &str) -> Fixture {
    let home = unique_home();
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("apps.yaml"), APPS).expect("apps");
    let nix = write_nix(&home, contract);
    let podman = write_podman(&home);
    let config = Config::parse(&format!(
        "manage_systemd = false\n[spec]\npath = \"apps.yaml\"\n[projects]\nnix_timeout_secs = 5\nbuild_timeout_secs = {timeout_secs}\nmax_build_log_bytes = 4096\nbuild_max_jobs = 1\nbuild_cores = 2\nnix_bin = \"{}\"\npodman_bin = \"{}\"\n",
        nix.display(),
        podman.display()
    ))
    .expect("config");
    let dirs = Dirs::new(&home, &config.paths);
    Github::save(
        &dirs.github,
        &GithubSettings {
            app_id: 7,
            slug: "platformd-test".to_string(),
            private_key_pem: TEST_KEY.to_string(),
            installation_id: Some(1),
            webhook_secret: None,
        },
    )
    .expect("settings");
    let (commit, base) = stub().await;
    Fixture {
        home,
        config,
        dirs,
        base,
        commit,
    }
}

fn unique_home() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let home = std::env::temp_dir().join(format!(
        "platformd-projects-build-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn contract_json() -> String {
    let db = "c".repeat(64);
    format!(
        "{{\"version\":1,\"apps\":{{\"web\":{{\"build\":{{\"output\":\"packages.{{system}}.image\"}},\"links\":[\"db\"],\"env\":[\"DATABASE_URL\"]}},\"db\":{{\"kind\":\"service\",\"image\":\"docker.io/library/postgres@sha256:{db}\",\"port\":5432}}}}}}"
    )
}

fn write_nix(home: &Path, contract: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = home.join("nix");
    let archive = home.join("built-image.tar");
    let body = format!(
        "#!/bin/sh
printf '%s\\n' \"$*\" >> '{home}/nix.log'
case \"$1\" in
  flake)
    printf '%s\\n' '{{\"locked\":{{\"rev\":\"{sha}\",\"narHash\":\"sha256-abc\"}}}}'
    ;;
  eval)
    printf '%s\\n' '{contract}'
    ;;
  build)
    if [ -f '{home}/sleep-build' ]; then
      sleep 5
      exit 0
    fi
    if [ -f '{home}/fail-build' ]; then
      printf 'boom {token}\\n' >&2
      exit 1
    fi
    out=''
    prev=''
    for arg in \"$@\"; do
      if [ \"$prev\" = '--out-link' ]; then out=\"$arg\"; fi
      prev=\"$arg\"
    done
    printf 'compiling\\n' >&2
    printf 'copying path\\n' >&2
    printf 'fake-image' > '{archive}'
    if [ -n \"$out\" ]; then ln -sf '{archive}' \"$out\"; fi
    printf '%s\\n' '{archive}'
    ;;
  store)
    if [ \"$2\" = 'gc' ] && [ -f '{home}/gc-denied' ]; then
      printf 'error: user is not in trusted-users\\n' >&2
      exit 1
    fi
    exit 0
    ;;
  *) exit 1 ;;
esac
",
        home = home.display(),
        sha = SHA,
        contract = contract,
        archive = archive.display(),
        token = TOKEN
    );
    std::fs::write(&path, body).expect("nix script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn write_podman(home: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = home.join("podman");
    let body = format!(
        "#!/bin/sh
printf '%s\\n' \"$*\" >> '{home}/podman.log'
case \"$1\" in
  load)
    if [ -f '{home}/fail-load' ]; then
      printf 'corrupt archive\\n' >&2
      exit 1
    fi
    rm -f '{home}/missing-image'
    if [ -f '{home}/load-id-only' ]; then
      printf 'Loaded image ID: sha256:{hex}\\n'
    else
      printf 'Loaded image: localhost/platformd/prospectus-web:built\\n'
    fi
    ;;
  image)
    if [ \"$2\" = 'inspect' ]; then
      if [ -f '{home}/missing-image' ]; then
        exit 1
      fi
      # Real Podman returns bare 64-hex without sha256: prefix.
      printf '%s\\n' '{hex}'
    else
      exit 1
    fi
    ;;
  tag|untag) exit 0 ;;
  *) exit 0 ;;
esac
",
        home = home.display(),
        hex = IMAGE_HEX
    );
    std::fs::write(&path, body).expect("podman script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

async fn stub() -> (Arc<Mutex<String>>, String) {
    let commit = Arc::new(Mutex::new(SHA.to_string()));
    let app = axum::Router::new()
        .fallback(handle)
        .with_state(Arc::clone(&commit));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (commit, format!("http://{address}"))
}

async fn handle(State(commit): State<Arc<Mutex<String>>>, request: Request) -> Response {
    let method = request.method().as_str();
    let path = request.uri().path();
    if method == "POST"
        && path.starts_with("/app/installations/")
        && path.ends_with("/access_tokens")
    {
        return Json(json!({
            "token": TOKEN,
            "expires_at": "2030-01-01T00:00:00Z"
        }))
        .into_response();
    }
    if method == "GET" && path == "/repos/acme/repo/branches/main" {
        let sha = commit.lock().expect("commit").clone();
        return Json(json!({"commit": {"sha": sha}})).into_response();
    }
    (axum::http::StatusCode::NOT_FOUND, "{}").into_response()
}

fn supported() -> bool {
    Command::new("timeout")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn name() -> Name {
    Name::new("prospectus").expect("name")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_build_contract_builds_loads_prunes_archive_and_caches_local_image() {
    if !supported() {
        return;
    }
    let f = fixture(5).await;
    let projects = f.projects();
    projects.sync("prospectus").expect("sync");

    let sys = platformd::runtime::projects::host_system();
    let nix_log = f.nix_log();
    assert!(
        nix_log.contains("--print-build-logs --log-format raw"),
        "{nix_log}"
    );
    assert!(
        nix_log.contains("--option max-jobs 1 --option cores 2"),
        "{nix_log}"
    );
    assert!(
        nix_log.contains(&format!("#packages.{sys}.image")),
        "{nix_log}"
    );
    assert!(nix_log.contains("store delete"), "{nix_log}");
    assert!(!nix_log.contains(TOKEN), "token must not appear in argv");

    let podman_log = f.podman_log();
    let local_ref = format!("localhost/platformd/prospectus-web:{IMAGE_HEX}");
    let load_pos = podman_log.find("load -i").expect("load");
    let inspect_pos = podman_log.find("image inspect").expect("inspect");
    let tag_pos = podman_log
        .find(&format!(
            "tag localhost/platformd/prospectus-web:built {local_ref}"
        ))
        .expect("tag");
    let untag_pos = podman_log
        .find(&format!(
            "untag {local_ref} localhost/platformd/prospectus-web:built"
        ))
        .expect("two-arg untag");
    assert!(
        load_pos < inspect_pos && inspect_pos < tag_pos && tag_pos < untag_pos,
        "{podman_log}"
    );

    let cached = f.cache_json();
    assert_eq!(cached["commit"], SHA);
    assert!(cached["contract"]["apps"]["web"]["build"].is_object());
    assert!(cached["contract"]["apps"]["web"].get("image").is_none());
    assert_eq!(cached["pinned_images"]["web"], local_ref);
    assert!(cached["pinned_images"]["db"]
        .as_str()
        .expect("db")
        .contains("@sha256:"));

    let build = projects.build(&name());
    assert_eq!(build.state, BuildState::Succeeded);
    assert_eq!(build.commit.as_deref(), Some(SHA));
    let log = std::fs::read_to_string(f.projects_root().join("builds/projects/prospectus.log"))
        .expect("log");
    assert!(log.contains("compiling"), "{log}");
    assert!(log.contains("copying path"), "{log}");
    assert!(log.contains("build succeeded"), "{log}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn id_only_podman_load_never_calls_untag() {
    if !supported() {
        return;
    }
    let f = fixture(5).await;
    std::fs::write(f.home.join("load-id-only"), b"").expect("marker");
    let projects = f.projects();
    projects.sync("prospectus").expect("sync");
    let podman_log = f.podman_log();
    assert!(podman_log.contains("tag sha256:"), "{podman_log}");
    assert!(
        !podman_log.contains("untag"),
        "ID-only load must NOT call untag: {podman_log}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_commit_reuses_local_image_and_missing_image_rebuilds() {
    if !supported() {
        return;
    }
    let f = fixture(5).await;
    let projects = f.projects();
    projects.sync("prospectus").expect("first sync");
    f.clear_logs();

    projects.sync("prospectus").expect("second sync");
    assert!(
        !f.nix_log().contains("build "),
        "must reuse without rebuilding"
    );
    assert!(
        f.podman_log().contains("image inspect"),
        "must verify local image exists"
    );

    f.clear_logs();
    std::fs::write(f.home.join("missing-image"), b"").expect("marker");
    projects.sync("prospectus").expect("rebuild sync");
    assert!(
        f.nix_log().contains("build "),
        "missing local image must trigger rebuild"
    );
    assert!(
        f.podman_log().contains("tag "),
        "rebuilt image must be retagged"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mixed_build_and_local_image_contract_reuses_without_rebuilding() {
    if !supported() {
        return;
    }
    let local_db = format!("localhost/platformd/prospectus-db:{IMAGE_HEX}");
    let contract = format!(
        "{{\"version\":1,\"apps\":{{\"web\":{{\"build\":{{\"output\":\"packages.{{system}}.image\"}},\"links\":[\"db\"],\"env\":[\"DATABASE_URL\"]}},\"db\":{{\"kind\":\"service\",\"image\":\"{local_db}\",\"port\":5432}}}}}}"
    );
    let f = fixture_with_contract(5, &contract).await;
    let projects = f.projects();
    projects.sync("prospectus").expect("first sync");
    f.clear_logs();

    projects.sync("prospectus").expect("same-commit sync");
    assert!(
        !f.nix_log().contains("build "),
        "mixed contract must reuse without rebuilding: {}",
        f.nix_log()
    );
    assert!(
        f.podman_log().contains("image inspect"),
        "reuse must inspect local image: {}",
        f.podman_log()
    );

    let cached = f.cache_json();
    assert_eq!(cached["pinned_images"]["db"], local_db);
    assert_eq!(
        cached["pinned_images"]["web"],
        format!("localhost/platformd/prospectus-web:{IMAGE_HEX}")
    );
    assert_eq!(projects.build(&name()).state, BuildState::Succeeded);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_build_timeout_and_load_failure_keep_previous_cache() {
    if !supported() {
        return;
    }
    let f = fixture(1).await;
    let projects = f.projects();
    projects.sync("prospectus").expect("initial sync");
    let before = std::fs::read(f.cache_path()).expect("cache bytes");

    f.set_commit(NEXT_SHA);
    std::fs::write(f.home.join("fail-build"), b"").expect("marker");
    let err = projects.sync("prospectus").expect_err("build fail");
    assert!(
        err.contains("web:") && err.contains("nix build exited 1"),
        "{err}"
    );
    assert_eq!(std::fs::read(f.cache_path()).expect("cache"), before);
    assert_eq!(projects.build(&name()).state, BuildState::Failed);
    let log = std::fs::read_to_string(f.projects_root().join("builds/projects/prospectus.log"))
        .expect("log");
    assert!(
        log.contains("<redacted>"),
        "secret token in stderr must be redacted: {log}"
    );
    assert!(!log.contains(TOKEN), "{log}");

    let _ = std::fs::remove_file(f.home.join("fail-build"));
    std::fs::write(f.home.join("sleep-build"), b"").expect("marker");
    let err = projects.sync("prospectus").expect_err("timeout");
    assert!(err.contains("timed out"), "{err}");
    let timed_out = projects.build(&name());
    assert!(
        timed_out.finished_at > timed_out.started_at,
        "finished_at must reflect completion, not the start timestamp: {timed_out:?}"
    );
    let _ = std::fs::remove_file(f.home.join("sleep-build"));

    std::fs::write(f.home.join("fail-load"), b"").expect("marker");
    let err = projects.sync("prospectus").expect_err("load fail");
    assert!(
        err.contains("web:") && err.contains("podman load failed"),
        "{err}"
    );
    assert_eq!(std::fs::read(f.cache_path()).expect("cache"), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nix_gc_handles_permission_denied_and_prunes_stale_cache() {
    if !supported() {
        return;
    }
    let f = fixture(5).await;
    let projects = f.projects();
    let tarball_dir = f.home.join(".cache/nix/tarball-cache-v2");
    std::fs::create_dir_all(&tarball_dir).expect("cache dir");
    let old_file = tarball_dir.join("old.tar.gz");
    std::fs::write(&old_file, b"old").expect("old file");

    std::fs::write(f.home.join("gc-denied"), b"").expect("marker");
    let future = platformd::unix_now().saturating_add(100_000);
    let report = projects.run_nix_gc(future);
    assert!(
        matches!(report.store, NixGcStatus::PermissionDenied(_)),
        "{report:?}"
    );
    assert_eq!(report.cache_files_removed, 1);
    assert!(!old_file.exists());
}

#[test]
fn build_log_sse_streams_snapshot_and_enforces_operator_auth() {
    if !supported() {
        return;
    }
    let home = unique_home();
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("apps.yaml"), APPS).expect("apps");
    let build_dir = home.join("projects/builds/projects");
    std::fs::create_dir_all(&build_dir).expect("build dir");
    std::fs::write(
        build_dir.join("prospectus.json"),
        json!({
            "id": "b-1",
            "state": "succeeded",
            "commit": SHA,
            "started_at": 100,
            "finished_at": 105,
        })
        .to_string(),
    )
    .expect("build json");
    std::fs::write(
        build_dir.join("prospectus.log"),
        "compiling\nbuild succeeded\n",
    )
    .expect("log");

    platformd::auth::init_proof_pool(platformd::auth::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    let now = platformd::unix_now();
    auth.bootstrap_owner("owner", "correct-horse-battery", now)
        .expect("owner");
    auth.accounts
        .register("viewer", "viewer-viewer-viewer", Role::Viewer, now)
        .expect("viewer");
    let owner_cookie = match auth
        .login("owner", "correct-horse-battery", now)
        .expect("login")
    {
        platformd::auth::LoginOutcome::Session(id) => id,
        other => panic!("unexpected: {other:?}"),
    };
    let viewer_cookie = match auth
        .login("viewer", "viewer-viewer-viewer", now)
        .expect("login")
    {
        platformd::auth::LoginOutcome::Session(id) => id,
        other => panic!("unexpected: {other:?}"),
    };
    let api = support::api(home, auth);
    let url = "/api/projects/prospectus/builds/b-1/logs/stream";

    assert_eq!(
        support::call(&api, support::request("GET", url)).status,
        401
    );
    assert_eq!(
        support::call(
            &api,
            support::with_cookie(support::request("GET", url), &viewer_cookie)
        )
        .status,
        403
    );
    assert_eq!(
        support::call(
            &api,
            support::with_cookie(
                support::request("GET", "/api/projects/prospectus/builds/wrong/logs/stream"),
                &owner_cookie
            )
        )
        .status,
        404
    );
    let resp = support::call(
        &api,
        support::with_cookie(support::request("GET", url), &owner_cookie),
    );
    assert_eq!(resp.status, 200, "{}", resp.body);
    assert_eq!(resp.content_type, "text/event-stream");
    assert!(resp.body.contains("event: log"), "{}", resp.body);
    assert!(resp.body.contains("compiling"), "{}", resp.body);
    assert!(resp.body.contains("event: done"), "{}", resp.body);
    assert!(
        resp.body.contains("\"state\":\"succeeded\""),
        "{}",
        resp.body
    );
}
