mod support;

use support::{api_with_files, home, login, login_request, owner, request};

#[test]
fn a_sign_in_does_not_rewrite_the_account_file() {
    let dir = home("platformd-state-writes", Some("login-accounts"));
    let api = api_with_files(&dir, owner());

    assert_eq!(support::call(&api, login_request("/")).status, 200);
    assert!(
        dir.join("accounts.json").exists(),
        "fixture: baseline written"
    );

    std::fs::remove_file(dir.join("accounts.json")).expect("fixture: drop accounts");
    let response = support::call(&api, login_request("/"));
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        !dir.join("accounts.json").exists(),
        "a sign-in changes sessions and audit, not accounts"
    );
}

#[test]
fn an_audit_only_change_does_not_rewrite_the_session_file() {
    let dir = home("platformd-state-writes", Some("audit-sessions"));
    let api = api_with_files(&dir, owner());
    let (id, csrf) = login(&api);

    let mut post = request("POST", "/api/reconcile");
    post.headers
        .insert("cookie".into(), format!("platformd_session={id}"));
    post.headers.insert("x-csrf-token".into(), csrf);
    std::fs::remove_file(dir.join("sessions.json")).ok();
    let response = support::call(&api, &post);
    assert_ne!(response.status, 403, "{}", response.body);
    assert!(
        !dir.join("sessions.json").exists(),
        "an audit-only change must not rewrite every session"
    );
}
