mod support;

#[path = "support/project_fixtures.rs"]
mod fixtures;

use aws_lc_rs::hmac;
use platformd::context::Api;
use platformd::runtime::config::Config;
use platformd::runtime::projects::{Github, GithubSettings};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const SECRET: &str = "test-webhook-secret-123";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

const APPS: &str = "apps: []
projects:
  - name: prospectus
    repo: acme/repo
    branch: main
    path: deploy
";

fn sign(secret: &str, body: &str) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let tag = hmac::sign(&key, body.as_bytes());
    let mut out = String::from("sha256=");
    for byte in tag.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn unique_home() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let home =
        std::env::temp_dir().join(format!("platformd-webhook-{}-{serial}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("home");
    home
}

fn webhook_api(secret: Option<&str>) -> (Arc<Api>, PathBuf) {
    let home = unique_home();
    std::fs::write(home.join("apps.yaml"), APPS).expect("apps");
    let config = Config::parse(
        "manage_systemd = false\n[spec]\npath = \"apps.yaml\"\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n[api]\npublic_url = \"https://platform.example.com/\"\n",
    )
    .expect("config");
    let dirs = platformd::runtime::Dirs::new(&home, &config.paths);
    Github::save(
        &dirs.github,
        &GithubSettings {
            app_id: 7,
            slug: "platformd-test".to_string(),
            private_key_pem: fixtures::PRIVATE_KEY.to_string(),
            installation_id: Some(42),
            webhook_secret: secret.map(str::to_string),
        },
    )
    .expect("settings");
    let api = Arc::new(Api::new(
        config,
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        support::owner(),
    ));
    (api, home)
}

fn send_webhook(
    api: &Arc<Api>,
    event: Option<&str>,
    body: &str,
    signature: Option<&str>,
    delivery: Option<&str>,
) -> platformd::transport::Response {
    let mut req = support::request("POST", "/api/github/webhook");
    req.body = body.to_string();
    req.headers
        .insert("content-type".into(), "application/json".into());
    if let Some(ev) = event {
        req.headers.insert("x-github-event".into(), ev.into());
    }
    if let Some(sig) = signature {
        req.headers.insert("x-hub-signature-256".into(), sig.into());
    }
    if let Some(id) = delivery {
        req.headers.insert("x-github-delivery".into(), id.into());
    }
    support::call(api, req)
}

fn json(resp: &platformd::transport::Response) -> Value {
    serde_json::from_str(&resp.body).expect("json body")
}

#[test]
fn webhook_auth_validation_and_dedup() {
    let (no_secret, _) = webhook_api(None);
    assert_eq!(
        send_webhook(&no_secret, Some("ping"), "{}", None, None).status,
        503
    );

    let (api, _) = webhook_api(Some(SECRET));
    assert_eq!(
        send_webhook(&api, None, "{}", Some("sha256=bad"), None).status,
        400
    );
    assert_eq!(
        send_webhook(&api, Some("ping"), "{}", None, None).status,
        401
    );
    assert_eq!(
        send_webhook(&api, Some("ping"), "{}", Some("sha256=00"), None).status,
        401
    );

    let body = "{}";
    let sig = sign(SECRET, body);
    let ok = send_webhook(&api, Some("ping"), body, Some(&sig), Some("deliv-1"));
    assert_eq!(ok.status, 200, "{}", ok.body);
    assert_eq!(json(&ok)["ok"], true);

    let dup = send_webhook(&api, Some("ping"), body, Some(&sig), Some("deliv-1"));
    assert_eq!(dup.status, 200);
    assert_eq!(json(&dup)["duplicate"], true);

    let bad_json = "{bad";
    let bad = send_webhook(
        &api,
        Some("push"),
        bad_json,
        Some(&sign(SECRET, bad_json)),
        None,
    );
    assert_eq!(bad.status, 400);

    let huge = "a".repeat(1_048_577);
    let too_big = send_webhook(&api, Some("ping"), &huge, Some(&sign(SECRET, &huge)), None);
    assert_eq!(too_big.status, 413);
}

#[test]
fn push_webhook_matches_case_insensitively_and_enforces_guards() {
    let (api, _) = webhook_api(Some(SECRET));

    let wrong_inst = json!({
        "ref": "refs/heads/main",
        "after": SHA,
        "repository": { "full_name": "acme/repo" },
        "installation": { "id": 999 }
    })
    .to_string();
    assert_eq!(
        send_webhook(
            &api,
            Some("push"),
            &wrong_inst,
            Some(&sign(SECRET, &wrong_inst)),
            None
        )
        .status,
        403
    );

    let push = json!({
        "ref": "refs/heads/main",
        "after": SHA,
        "repository": { "full_name": "Acme/Repo" },
        "installation": { "id": 42 }
    })
    .to_string();
    let resp = send_webhook(&api, Some("push"), &push, Some(&sign(SECRET, &push)), None);
    assert_eq!(resp.status, 200, "{}", resp.body);
    assert_eq!(json(&resp)["accepted"], json!(["prospectus"]));

    let pr = json!({
        "action": "opened",
        "number": 9,
        "installation": { "id": 42 },
        "pull_request": {
            "base": { "ref": "main", "repo": { "full_name": "acme/repo" } },
            "head": { "ref": "feat/off", "sha": SHA, "repo": { "full_name": "acme/repo" } }
        }
    })
    .to_string();
    let resp = send_webhook(
        &api,
        Some("pull_request"),
        &pr,
        Some(&sign(SECRET, &pr)),
        None,
    );
    assert_eq!(resp.status, 200);
    assert_eq!(json(&resp)["ignored"], "event");
}

#[test]
fn settings_api_manages_webhook_secret() {
    let (api, _) = webhook_api(Some(SECRET));
    let (id, csrf) = support::login(&api);
    let get = support::call(
        &api,
        support::with_cookie(support::request("GET", "/api/github/settings"), &id),
    );
    let get_json = json(&get);
    assert_eq!(get_json["has_webhook_secret"], true);
    assert_eq!(
        get_json["webhook_url"],
        "https://platform.example.com/api/github/webhook"
    );
    assert!(!get.body.contains(SECRET));

    let bad_save =
        json!({ "app_id": 7, "slug": "platformd-test", "webhook_secret": "short" }).to_string();
    assert_eq!(
        support::call(
            &api,
            support::json_request("PUT", "/api/github/settings", &bad_save, &id, &csrf)
        )
        .status,
        400
    );

    let keep_secret =
        json!({ "app_id": 7, "slug": "platformd-test", "webhook_secret": "" }).to_string();
    let kept = support::call(
        &api,
        support::json_request("PUT", "/api/github/settings", &keep_secret, &id, &csrf),
    );
    assert_eq!(kept.status, 200);
    assert_eq!(json(&kept)["has_webhook_secret"], true);
}
