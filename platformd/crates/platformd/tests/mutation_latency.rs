mod support;

use platformd::auth::{Accounts, AuthState, LoginOutcome, Sessions};
use platformd::context::Api;
use platformd::transport::Request;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@e.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@e.com")
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn grouping_answers_without_waiting_for_the_node() {
    let dir = std::env::temp_dir().join(format!("platformd-timing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let digest = "ef".repeat(32);
    std::fs::write(dir.join("apps.yaml"), format!(
        "apps:\n  - name: loose-one\n    profile: generic\n    image: example.com/a:1@sha256:{digest}\n    port: 8102\n    mem: 256MiB\n"
    )).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "seed"]);
    platformd::auth::init_proof_pool(platformd::runtime::policy::AuthPolicy::default());
    let mut auth = AuthState::new(Accounts::default(), Sessions::default());
    auth.bootstrap_owner("owner", "correct-horse-battery", platformd::unix_now())
        .unwrap();
    let api = Arc::new(Api::new(
        platformd::runtime::config::Config::parse(
            "manage_systemd = false\n[paths]\nstate = \"state.json\"\nsnapshot = \"snapshot/status.json\"\n[dns]\nsuffix = \"helmyl.com\"\n",
        )
        .unwrap(),
        dir.clone(),
        Arc::new(AtomicBool::new(false)),
        auth,
    ));
    let (id, csrf) = {
        let mut g = api.auth.write().unwrap();
        let id = match g
            .login("owner", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            LoginOutcome::Session(id) => id,
            o => panic!("{o:?}"),
        };
        let csrf = g.issue_csrf(&id, platformd::unix_now());
        (id, csrf)
    };
    let mut request = Request {
        method: "POST".into(),
        path: "/api/apps/group".into(),
        query: BTreeMap::new(),
        headers: BTreeMap::new(),
        body: r#"{"deployment":"e2e","apps":["loose-one"]}"#.into(),
        client_ip: None,
    };
    request
        .headers
        .insert("cookie".into(), format!("platformd_session={id}"));
    request.headers.insert("x-csrf-token".into(), csrf);
    request
        .headers
        .insert("content-type".into(), "application/json".into());
    let started = std::time::Instant::now();
    let response = support::call(&api, &request);
    let elapsed = started.elapsed();
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "a commit must not wait for a node-wide reconcile; took {elapsed:?}"
    );
    println!("group answered in {elapsed:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
