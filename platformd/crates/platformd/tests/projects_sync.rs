use axum::extract::{Request, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use platform_domain::ProjectSource;
use platformd::runtime::config::Config;
use platformd::runtime::projects::{Github, GithubSettings, Projects};
use platformd::runtime::Dirs;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const NEXT_SHA: &str = "fedcba9876543210fedcba9876543210fedcba98";
const TOKEN: &str = "ghs_test_token";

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

    fn write_cache_json(&self, value: &Value) {
        std::fs::write(
            self.cache_path(),
            serde_json::to_vec_pretty(value).expect("serialize"),
        )
        .expect("write cache");
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.home.join("nix.log")).unwrap_or_default()
    }

    fn env_log(&self) -> String {
        std::fs::read_to_string(self.home.join("nix.env")).unwrap_or_default()
    }

    fn set_commit(&self, commit: &str) {
        *self.commit.lock().expect("commit") = commit.to_string();
    }
}

async fn fixture() -> Fixture {
    let home = unique_home();
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("apps.yaml"), APPS).expect("apps");
    let script = write_script(&home);
    let config = Config::parse(&format!(
        "[spec]\npath = \"apps.yaml\"\n[projects]\nnix_timeout_secs = 5\nnix_bin = \"{}\"\n",
        script.display()
    ))
    .expect("config");
    let dirs = Dirs::new(&home, &config.paths);
    Github::save(&dirs.github, &settings()).expect("settings");
    let (commit, base) = stub().await;
    Fixture {
        home,
        config,
        dirs,
        base,
        commit,
    }
}

fn settings() -> GithubSettings {
    GithubSettings {
        app_id: 7,
        slug: "platformd-test".to_string(),
        private_key_pem: TEST_KEY.to_string(),
        installation_id: Some(1),
        webhook_secret: None,
    }
}

fn unique_home() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let home = std::env::temp_dir().join(format!(
        "platformd-projects-sync-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn contract_json() -> String {
    let web = "a".repeat(64);
    let db = "b".repeat(64);
    format!(
        "{{\"version\":1,\"apps\":{{\"web\":{{\"profile\":\"go\",\"image\":\"ghcr.io/acme/web@sha256:{web}\",\"links\":[\"db\"],\"secrets\":true,\"env\":[\"DATABASE_URL\"]}},\"db\":{{\"kind\":\"service\",\"profile\":\"generic\",\"image\":\"docker.io/library/postgres@sha256:{db}\",\"port\":5432,\"mem\":\"128MiB\"}}}}}}"
    )
}

fn write_script(home: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = home.join("nix");
    let body = format!(
        "#!/bin/sh
printf '%s\\n' \"$*\" >> '{home}/nix.log'
printf '%s\\n' \"$NIX_CONFIG\" >> '{home}/nix.env'
if [ -n \"$NIX_USER_CONF_FILES\" ] && [ -f \"$NIX_USER_CONF_FILES\" ]; then
  cat \"$NIX_USER_CONF_FILES\" >> '{home}/nix.env'
fi
if [ \"$1\" = eval ] && [ -f '{home}/fail-eval' ]; then
  printf '%s\\n' 'eval failed' >&2
  exit 1
fi
if [ \"$1\" = flake ]; then
  printf '%s\\n' '{{\"locked\":{{\"rev\":\"{sha}\",\"narHash\":\"sha256-abc\"}}}}'
else
  printf '%s\\n' '{contract}'
fi
",
        home = home.display(),
        sha = SHA,
        contract = contract_json()
    );
    std::fs::write(&path, body).expect("script");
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
    let address = listener.local_addr().expect("stub address");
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

fn invocations(fixture: &Fixture, needle: &str) -> usize {
    fixture
        .log()
        .lines()
        .filter(|line| line.contains(needle))
        .count()
}

fn source() -> ProjectSource {
    platform_domain::parse_fleet(APPS)
        .expect("spec")
        .projects
        .into_iter()
        .next()
        .expect("project")
}

fn name() -> platform_domain::Name {
    platform_domain::Name::new("prospectus").expect("name")
}

fn projects_supported() -> bool {
    Command::new("timeout")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn evaluate_derives_apps_without_writing_the_cache() {
    if !projects_supported() {
        eprintln!("skipping: timeout is not installed");
        return;
    }
    let fixture = fixture().await;
    let projects = fixture.projects();
    let apps = projects.evaluate(&source()).expect("evaluate");
    let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    assert_eq!(names, vec!["prospectus-db", "prospectus-web"]);
    assert!(!fixture.cache_path().exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sync_writes_the_cache_and_runs_metadata_then_eval() {
    if !projects_supported() {
        eprintln!("skipping: timeout is not installed");
        return;
    }
    let fixture = fixture().await;
    let projects = fixture.projects();
    projects.sync("prospectus").expect("sync");
    let cached = fixture.cache_json();
    let yaml = cached["apps_yaml"].as_str().expect("apps_yaml");
    let apps = platform_domain::parse(yaml).expect("apps");
    let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    assert_eq!(names, vec!["prospectus-db", "prospectus-web"]);
    assert!(cached["pinned_images"]["web"]
        .as_str()
        .expect("web image")
        .contains("@sha256:"));
    let status = projects.status(&name());
    assert_eq!(status.last_error, None);
    assert_eq!(status.commit.as_deref(), Some(SHA));
    assert_eq!(invocations(&fixture, "flake metadata"), 1);
    assert_eq!(invocations(&fixture, "eval --json"), 1);
    assert!(fixture
        .log()
        .contains(&format!("github:acme/repo/{SHA}?dir=deploy")));
    assert!(fixture.log().contains("--no-write-lock-file"));
    assert!(fixture.log().contains("allow-import-from-derivation false"));
    assert!(fixture.env_log().contains(TOKEN));
    assert!(!fixture.log().contains(TOKEN));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_digest_only_contract_at_the_same_commit_skips_nix() {
    if !projects_supported() {
        eprintln!("skipping: timeout is not installed");
        return;
    }
    let fixture = fixture().await;
    let projects = fixture.projects();
    projects.sync("prospectus").expect("first sync");
    projects.sync("prospectus").expect("second sync");
    assert_eq!(invocations(&fixture, "flake metadata"), 1);
    assert_eq!(invocations(&fixture, "eval --json"), 1);
    let status = projects.status(&name());
    assert_eq!(status.last_error, None);
    assert_eq!(status.commit.as_deref(), Some(SHA));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tag_at_the_same_commit_repins_from_the_cache_without_nix() {
    if !projects_supported() {
        eprintln!("skipping: timeout is not installed");
        return;
    }
    let fixture = fixture().await;
    let projects = fixture.projects();
    projects.sync("prospectus").expect("first sync");
    let mut cached = fixture.cache_json();
    cached["contract"]["apps"]["web"]["image"] = json!("ghcr.io/acme/web:main");
    fixture.write_cache_json(&cached);
    let repin = projects.sync("prospectus");
    if let Err(err) = repin {
        assert!(
            err.contains("https://ghcr.io/v2/acme/web/manifests/main")
                || err.contains("ghcr.io needs a login"),
            "expected registry repin attempt, got: {err}"
        );
    } else {
        let cached = fixture.cache_json();
        assert!(cached["pinned_images"]["web"]
            .as_str()
            .expect("web image")
            .contains("@sha256:"));
        assert_eq!(
            cached["contract"]["apps"]["web"]["image"].as_str(),
            Some("ghcr.io/acme/web:main")
        );
        assert_eq!(projects.status(&name()).last_error, None);
    }
    assert_eq!(invocations(&fixture, "flake metadata"), 1);
    assert_eq!(invocations(&fixture, "eval --json"), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_eval_keeps_the_cache_and_records_the_error() {
    if !projects_supported() {
        eprintln!("skipping: timeout is not installed");
        return;
    }
    let fixture = fixture().await;
    let projects = fixture.projects();
    projects.sync("prospectus").expect("first sync");
    let before = std::fs::read(fixture.cache_path()).expect("cache bytes");
    fixture.set_commit(NEXT_SHA);
    std::fs::write(fixture.home.join("fail-eval"), b"").expect("marker");
    let error = projects.sync("prospectus").expect_err("sync fails");
    assert!(error.contains("nix exited 1"));
    let after = std::fs::read(fixture.cache_path()).expect("cache bytes");
    assert_eq!(before, after);
    let status = projects.status(&name());
    assert!(status.last_error.is_some());
    assert_eq!(status.commit.as_deref(), Some(SHA));
}
