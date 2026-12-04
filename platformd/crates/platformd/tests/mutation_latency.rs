mod support;

use support::{api_with_auth, home, login, owner, request};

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
    let dir = home("platformd-timing", None);
    let digest = "ef".repeat(32);
    std::fs::write(dir.join("apps.yaml"), format!(
        "apps:\n  - name: loose-one\n    profile: generic\n    image: example.com/a:1@sha256:{digest}\n    port: 8102\n    mem: 256MiB\n"
    )).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "seed"]);
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let mut request = request("POST", "/api/apps/group");
    request.body = r#"{"deployment":"e2e","apps":["loose-one"]}"#.into();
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
