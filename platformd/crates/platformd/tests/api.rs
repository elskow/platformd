mod support;

use platformd::auth::{LoginOutcome, Role};
use support::{
    api_with_auth, home, json_request, login, owner, request, with_cookie, with_csrf_header,
};

fn apps_yaml() -> String {
    let digest = "ab".repeat(32);
    format!(
        "apps:\n\
        \x20 - name: e2e-web\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 8101\n\
        \x20   deployment: e2e\n\
        \x20   mem: 256MiB\n\
        \x20 - name: e2e-db\n\
        \x20   kind: service\n\
        \x20   health: tcp\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 5432\n\
        \x20   deployment: e2e\n\
        \x20   mem: 256MiB\n\
        \x20 - name: loose-app\n\
        \x20   image: example.com/a:1@sha256:{digest}\n\
        \x20   port: 8102\n\
        \x20   mem: 256MiB\n\
        routes:\n\
        \x20 - name: e2e-web\n"
    )
}

fn assert_json(response: &platformd::transport::Response) {
    assert_eq!(
        response.content_type, "application/json",
        "every /api response is JSON: {}",
        response.body
    );
}

fn json(response: &platformd::transport::Response) -> serde_json::Value {
    assert_json(response);
    serde_json::from_str(&response.body).unwrap_or_else(|e| panic!("{}: {e}", response.body))
}

#[test]
fn session_names_the_caller_and_hands_out_a_csrf_token() {
    let dir = home("platformd-api-test", Some("session"));
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/session"), &id));
    assert_eq!(response.status, 200);
    let body = json(&response);
    assert_eq!(body["user"], "owner");
    assert_eq!(body["role"], "owner");
    assert_eq!(body["can_operate"], true);
    assert!(
        body["csrf"].as_str().is_some_and(|token| !token.is_empty()),
        "the SPA needs a token to mutate: {body}"
    );
}

#[test]
fn only_authenticated_reads_keep_observation_hot() {
    let api = api_with_auth(owner(), home("platformd-api-test", Some("interest")));
    let (id, _) = login(&api);
    let before = api.reads();
    let read = support::call(&api, with_cookie(request("GET", "/api/session"), &id));
    assert_eq!(read.status, 200);
    assert_eq!(api.reads(), before + 1, "an authorized read counts");
    let _ = support::call(&api, request("GET", "/api/auth/mode"));
    assert_eq!(api.reads(), before + 1, "a public probe does not");
    let _ = support::call(&api, request("GET", "/api/session"));
    assert_eq!(api.reads(), before + 1, "an unauthorized read does not");
}

#[test]
fn session_is_closed_without_one() {
    let dir = home("platformd-api-test", Some("session-closed"));
    let api = api_with_auth(owner(), dir);
    let response = support::call(&api, request("GET", "/api/session"));
    assert_eq!(response.status, 401);
    assert_eq!(json(&response)["error"], "sign in required");
}

#[test]
fn apps_are_grouped_by_deployment() {
    let dir = home("platformd-api-test", Some("apps-grouped"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    assert_eq!(response.status, 200);
    let body = json(&response);
    let deployments = body["deployments"].as_array().expect("deployments");
    assert_eq!(deployments.len(), 1, "one card for e2e: {body}");
    let card = &deployments[0];
    assert_eq!(card["name"], "e2e");
    assert_eq!(card["total"], 2);
    assert_eq!(card["members"].as_array().unwrap().len(), 2);
    let ungrouped = body["ungrouped"].as_array().expect("ungrouped");
    assert_eq!(ungrouped.len(), 1);
    assert_eq!(ungrouped[0]["name"], "loose-app");
}

#[test]
fn a_service_carries_no_public_url() {
    let dir = home("platformd-api-test", Some("apps-url"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    let body = json(&response);
    let members = body["deployments"][0]["members"].as_array().unwrap();
    let web = members.iter().find(|m| m["name"] == "e2e-web").unwrap();
    let db = members.iter().find(|m| m["name"] == "e2e-db").unwrap();
    assert_eq!(web["url"], "https://e2e-web.helmyl.com");
    assert!(db.get("url").is_none(), "a service has no route: {db}");
    assert_eq!(db["kind"], "service");
}

#[test]
fn an_unreconciled_app_is_pending_not_missing() {
    let dir = home("platformd-api-test", Some("apps-pending"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    let body = json(&response);
    let row = &body["ungrouped"][0];
    assert_eq!(row["lifecycle"], "unconfigured");
    assert_eq!(row["pending"], true);
    assert_eq!(row["detail"], "Waiting for the node to apply this change.");
}

#[test]
fn a_deployment_is_never_invented_from_state() {
    let dir = home("platformd-api-test", Some("apps-ghost"));
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").unwrap();
    let api = api_with_auth(owner(), dir);
    api.store
        .update(&api.state_path(), |state| {
            state.workloads.insert(
                "ghost".to_string(),
                platformd::runtime::workloads::WorkloadState {
                    lifecycle: platformd::runtime::workloads::Lifecycle::Running,
                    port: 8101,
                    kind: platform_domain::Kind::Web,
                    deployment: Some("ghost-group".to_string()),
                    always_on: false,
                    missing_env_file: None,
                    since: 1,
                    last_active: 1,
                },
            );
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("fixture: seed state");
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    let body = json(&response);
    assert_eq!(
        body["deployments"].as_array().map(Vec::len),
        Some(0),
        "state alone cannot create a group: {body}"
    );
}

#[test]
fn an_empty_yaml_is_an_empty_view() {
    let dir = home("platformd-api-test", Some("apps-empty"));
    std::fs::write(dir.join("apps.yaml"), "").unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(
        body["deployments"].as_array().map(Vec::len),
        Some(0),
        "empty yaml declares no deployments: {body}"
    );
    assert_eq!(
        body["ungrouped"].as_array().map(Vec::len),
        Some(0),
        "empty yaml leaves nothing ungrouped: {body}"
    );
}

#[test]
fn a_broken_yaml_is_an_error_not_a_panic() {
    let dir = home("platformd-api-test", Some("apps-broken"));
    std::fs::write(dir.join("apps.yaml"), "apps:\n  - name: x\n").unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    assert_eq!(response.status, 500, "{}", response.body);
    assert!(json(&response)["error"]
        .as_str()
        .unwrap()
        .contains("does not parse"));
}

#[test]
fn the_client_csrf_header_is_accepted() {
    let dir = home("platformd-api-test", Some("csrf-header"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let mut post = request("POST", "/api/reconcile");
    post.body = String::new();
    let post = with_csrf_header(with_cookie(post, &id), &csrf);
    let response = support::call(&api, &post);
    assert_ne!(
        response.status, 403,
        "the header form must satisfy CSRF: {}",
        response.body
    );
}

#[test]
fn a_form_csrf_field_still_works() {
    let dir = home("platformd-api-test", Some("csrf-field"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let mut post = request("POST", "/api/reconcile");
    post.body = format!("csrf={csrf}");
    post.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let response = support::call(&api, with_cookie(post, &id));
    assert_ne!(response.status, 403, "{}", response.body);
}

#[test]
fn a_missing_token_blocks_an_authenticated_mutation() {
    let dir = home("platformd-api-test", Some("csrf-missing"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let refused = support::call(&api, with_cookie(request("POST", "/api/reconcile"), &id));
    assert_eq!(
        refused.status, 403,
        "an authenticated POST still needs its token: {}",
        refused.body
    );
    assert!(json(&refused)["error"]
        .as_str()
        .unwrap()
        .contains("missing security token"));
    let accepted = support::call(
        &api,
        with_csrf_header(with_cookie(request("POST", "/api/reconcile"), &id), &csrf),
    );
    assert_ne!(accepted.status, 403, "{}", accepted.body);
}

#[test]
fn a_wrong_token_is_refused() {
    let dir = home("platformd-api-test", Some("csrf-wrong"));
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(
        &api,
        with_csrf_header(
            with_cookie(request("POST", "/api/reconcile"), &id),
            "not-a-real-token",
        ),
    );
    assert_eq!(response.status, 403);
    assert!(json(&response)["error"]
        .as_str()
        .unwrap()
        .contains("token expired"));
}

#[test]
fn a_foreign_origin_is_refused() {
    let dir = home("platformd-api-test", Some("origin-foreign"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let mut post = request("POST", "/api/reconcile");
    post.headers
        .insert("host".into(), "console.example.com".into());
    post.headers
        .insert("origin".into(), "https://evil.example.com".into());
    let post = with_csrf_header(with_cookie(post, &id), &csrf);
    let response = support::call(&api, &post);
    assert_eq!(response.status, 403);
    assert_eq!(json(&response)["error"], "bad origin");
}

#[test]
fn the_matching_origin_passes() {
    let dir = home("platformd-api-test", Some("origin-match"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let mut post = request("POST", "/api/reconcile");
    post.headers
        .insert("host".into(), "console.example.com".into());
    post.headers
        .insert("origin".into(), "https://console.example.com".into());
    let post = with_csrf_header(with_cookie(post, &id), &csrf);
    let response = support::call(&api, &post);
    assert_ne!(response.status, 403, "{}", response.body);
}

#[test]
fn a_viewer_can_read_but_not_mutate() {
    let dir = home("platformd-api-test", Some("viewer"));
    let mut auth = owner();
    auth.accounts
        .register(
            "viewer",
            "viewer-password",
            Role::Viewer,
            platformd::unix_now(),
        )
        .unwrap();
    let api = api_with_auth(auth, dir.clone());
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let (id, csrf) = {
        let mut guard = api.auth.write().unwrap();
        let id = match guard
            .login("viewer", "viewer-password", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            LoginOutcome::Session(id) => id,
            other => panic!("{other:?}"),
        };
        let csrf = guard.issue_csrf(&id, platformd::unix_now());
        (id, csrf)
    };
    let read = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    assert_eq!(read.status, 200);
    let write = support::call(
        &api,
        with_csrf_header(with_cookie(request("POST", "/api/reconcile"), &id), &csrf),
    );
    assert_eq!(write.status, 403);
    assert_eq!(json(&write)["error"], "insufficient role");
}

#[test]
fn the_snapshot_keeps_kind_and_deployment() {
    let dir = home("platformd-api-test", Some("snapshot"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    {
        use platformd::runtime::workloads::{Lifecycle, WorkloadState};
        api.store
            .update::<(), platformd::runtime::workloads::StateError>(&api.state_path(), |state| {
                state.workloads.insert(
                    "e2e-db".to_string(),
                    WorkloadState {
                        lifecycle: Lifecycle::Running,
                        port: 5432,
                        kind: platform_domain::Kind::Service,
                        deployment: Some("e2e".to_string()),
                        always_on: false,
                        missing_env_file: None,
                        since: 1,
                        last_active: 1,
                    },
                );
                Ok(())
            })
            .unwrap();
    }
    let response = support::call(&api, with_cookie(request("GET", "/api/snapshot"), &id));
    assert_eq!(response.status, 200);
    let body = json(&response);
    let app = &body["apps"][0];
    assert_eq!(app["kind"], "service");
    assert_eq!(app["deployment"], "e2e");
}

#[test]
fn app_detail_describes_the_declared_app() {
    let dir = home("platformd-api-test", Some("detail-facts"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/apps/e2e-db"), &id));
    assert_eq!(response.status, 200);
    assert_json(&response);
    let body = json(&response);
    assert_eq!(body["name"], "e2e-db");
    assert_eq!(body["kind"], "service");
    assert_eq!(body["deployment"], "e2e");
    assert_eq!(body["port"], 5432);
    assert!(body["url"].is_null(), "a service has no route: {body}");
    assert!(
        body["image"]
            .as_str()
            .unwrap_or_default()
            .contains("sha256:"),
        "the pinned image is shown: {body}"
    );
    assert!(
        body["logs"].is_array(),
        "an operator gets a log array, empty or not: {body}"
    );
    assert_eq!(body["logs_visible"], true);
}

#[test]
fn a_web_app_reports_its_route() {
    let dir = home("platformd-api-test", Some("detail-route"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let body = json(&support::call(
        &api,
        with_cookie(request("GET", "/api/apps/e2e-web"), &id),
    ));
    assert_eq!(body["url"], "https://e2e-web.helmyl.com");
}

#[test]
fn an_undeclared_app_is_a_404_not_an_empty_page() {
    let dir = home("platformd-api-test", Some("detail-missing"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/ghost-app"), &id),
    );
    assert_eq!(response.status, 404);
    assert_json(&response);
}

#[test]
fn a_viewer_reads_the_app_but_not_its_logs() {
    let dir = home("platformd-api-test", Some("detail-viewer"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let mut auth = owner();
    auth.accounts
        .register(
            "watcher",
            "correct-horse-battery",
            Role::Viewer,
            platformd::unix_now(),
        )
        .expect("viewer");
    let api = api_with_auth(auth, dir);
    let id = {
        let mut guard = api.auth.write().unwrap();
        match guard
            .login("watcher", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            LoginOutcome::Session(id) => id,
            other => panic!("expected a session, got {other:?}"),
        }
    };
    let response = support::call(&api, with_cookie(request("GET", "/api/apps/e2e-db"), &id));
    assert_eq!(response.status, 200, "a viewer may read the app");
    let body = json(&response);
    assert_eq!(body["logs_visible"], false);
    assert_eq!(
        body["logs"].as_array().map(Vec::len),
        Some(0),
        "a viewer's log array is empty, never filtered client-side: {body}"
    );
}

fn committed_home(tag: &str) -> std::path::PathBuf {
    let dir = home("platformd-api-test", Some(tag));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).expect("fixture: seed apps.yaml");
    dir
}

#[test]
fn grouping_moves_apps_and_reports_the_count() {
    let dir = committed_home("api-group");
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/apps/group",
            r#"{"deployment":"storefront","apps":["loose-app"]}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    let body = json(&response);
    assert_eq!(body["deployment"], "storefront");
    assert_eq!(body["moved"], 1);
    let written = std::fs::read_to_string(dir.join("apps.yaml")).unwrap();
    assert!(
        written.contains("deployment: storefront"),
        "the move is committed: {written}"
    );
}

#[test]
fn grouping_refuses_an_unknown_app_with_a_400() {
    let dir = committed_home("api-group-missing");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/apps/group",
            r#"{"deployment":"storefront","apps":["ghost-app"]}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 400);
    assert_json(&response);
    assert!(json(&response)["error"]
        .as_str()
        .unwrap_or_default()
        .contains("no longer declared"),);
}

#[test]
fn grouping_needs_a_json_body() {
    let dir = home("platformd-api-test", Some("api-group-form"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let request = with_cookie(
        with_csrf_header(request("POST", "/api/apps/group"), &csrf),
        &id,
    );
    let response = support::call(&api, &request);
    assert_eq!(
        response.status, 415,
        "a form body is refused, not silently parsed"
    );
    assert_json(&response);
}

#[test]
fn retry_refuses_an_app_that_is_not_failed() {
    let dir = committed_home("api-retry");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        with_cookie(
            with_csrf_header(request("POST", "/api/apps/e2e-db/retry"), &csrf),
            &id,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    assert_eq!(
        json(&response)["retried"],
        false,
        "nothing had failed, so nothing was retried"
    );
}

#[test]
fn retrying_a_failed_app_reports_true() {
    use platformd::runtime::workloads::{Lifecycle, WorkloadState};

    let dir = committed_home("api-retry-failed");
    let api = api_with_auth(owner(), dir);
    api.store
        .update(&api.state_path(), |state| {
            state.workloads.insert(
                "e2e-db".to_string(),
                WorkloadState {
                    lifecycle: Lifecycle::Failed,
                    port: 5432,
                    kind: platform_domain::Kind::Service,
                    deployment: Some("e2e".to_string()),
                    always_on: false,
                    missing_env_file: None,
                    since: 1,
                    last_active: 1,
                },
            );
            Ok::<(), platformd::runtime::workloads::StateError>(())
        })
        .expect("fixture: seed a failed workload");

    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        with_cookie(
            with_csrf_header(request("POST", "/api/apps/e2e-db/retry"), &csrf),
            &id,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(
        json(&response)["retried"],
        true,
        "a failed workload was retried: {}",
        response.body
    );
}

#[test]
fn stopping_a_deployment_records_the_marker_and_starting_clears_it() {
    let dir = home("platformd-api-test", Some("api-deploy-marker"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let stop = support::call(
        &api,
        with_cookie(
            with_csrf_header(request("POST", "/api/deployments/e2e/stop"), &csrf),
            &id,
        ),
    );
    json(&stop);
    let state = platformd::runtime::workloads::State::load(&api.state_path())
        .expect("fixture: the state file the stop wrote");
    assert!(
        state.stopped_deployments.contains("e2e"),
        "a stop through the API must be persisted for the reconciler: {}",
        stop.body
    );

    let start = support::call(
        &api,
        with_cookie(
            with_csrf_header(request("POST", "/api/deployments/e2e/start"), &csrf),
            &id,
        ),
    );
    json(&start);
    let state = platformd::runtime::workloads::State::load(&api.state_path())
        .expect("fixture: the state file the start wrote");
    assert!(
        !state.stopped_deployments.contains("e2e"),
        "a start through the API must clear the stop marker: {}",
        start.body
    );
}

#[test]
fn an_unknown_deployment_action_is_a_404() {
    let dir = home("platformd-api-test", Some("api-deploy-action"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        with_cookie(
            with_csrf_header(request("POST", "/api/deployments/e2e/explode"), &csrf),
            &id,
        ),
    );
    assert_eq!(response.status, 404);
}

#[test]
fn a_viewer_cannot_group_apps() {
    let dir = home("platformd-api-test", Some("api-group-viewer"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let mut auth = owner();
    auth.accounts
        .register(
            "watcher",
            "correct-horse-battery",
            Role::Viewer,
            platformd::unix_now(),
        )
        .expect("viewer");
    let api = api_with_auth(auth, dir);
    let (id, csrf) = {
        let mut guard = api.auth.write().unwrap();
        let id = match guard
            .login("watcher", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            LoginOutcome::Session(id) => id,
            other => panic!("expected a session, got {other:?}"),
        };
        let csrf = guard.issue_csrf(&id, platformd::unix_now());
        (id, csrf)
    };
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/apps/group",
            r#"{"deployment":"storefront","apps":["loose-app"]}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 403, "a viewer may not regroup apps");
}

#[test]
fn retry_answers_on_both_paths_the_clients_use() {
    let dir = committed_home("api-retry-paths");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    for path in ["/api/workloads/e2e-db/retry", "/api/apps/e2e-db/retry"] {
        let response = support::call(
            &api,
            with_cookie(with_csrf_header(request("POST", path), &csrf), &id),
        );
        assert_ne!(
            response.status, 404,
            "{path} must route; the SPA and the plan disagree on spelling and both must work"
        );
        assert_json(&response);
    }
}

#[test]
fn the_dashboard_api_reports_health_and_attention() {
    let dir = home("platformd-api-test", Some("api-dashboard"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/dashboard"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    let body = json(&response);
    for key in ["summary", "attention", "attention_total", "unmanaged"] {
        assert!(!body[key].is_null(), "{key} is present: {body}");
    }
    assert!(body["summary"]["total"].is_number(), "counts are numbers");
    assert!(body["attention"].is_array());
}

#[test]
fn users_api_lists_accounts_and_roles() {
    let dir = home("platformd-api-test", Some("api-users"));
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/users"), &id));
    assert_eq!(response.status, 200);
    assert_json(&response);
    let body = json(&response);
    let users = body["users"].as_array().expect("users");
    assert!(users.iter().any(|u| u["username"] == "owner"));
    assert!(
        body["roles"].as_array().is_some_and(|r| r.len() == 3),
        "owner, operator, viewer: {body}"
    );
}

#[test]
fn a_created_user_can_sign_in() {
    let dir = home("platformd-api-test", Some("api-user-create"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/users",
            r#"{"username":"ops","password":"correct-horse-battery"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 201, "{}", response.body);
    assert_eq!(json(&response)["username"], "ops");
    let mut guard = api.auth.write().unwrap();
    assert!(
        matches!(
            guard
                .login("ops", "correct-horse-battery", platformd::unix_now())
                .expect("the proof pool is initialized"),
            LoginOutcome::Session(_)
        ),
        "the password the owner set is the one that works"
    );
}

#[test]
fn an_owner_cannot_change_their_own_role() {
    let dir = home("platformd-api-test", Some("api-user-self-role"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/users/owner/role",
            r#"{"role":"viewer"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 400);
    assert!(
        json(&response)["error"]
            .as_str()
            .unwrap_or_default()
            .contains("your own role"),
        "{}",
        response.body
    );
}

#[test]
fn an_owner_cannot_disable_themselves_through_the_api() {
    let dir = home("platformd-api-test", Some("api-user-self-toggle"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request("POST", "/api/users/owner/toggle", "{}", &id, &csrf),
    );
    assert_eq!(response.status, 400);
    assert_eq!(json(&response)["error"], "You cannot disable yourself.");
    let guard = api.auth.read().unwrap();
    let owner = guard.accounts.get("owner").expect("owner survives");
    assert!(!owner.disabled);
}

#[test]
fn an_operator_cannot_reach_the_admin_api() {
    let dir = home("platformd-api-test", Some("api-users-operator"));
    let mut auth = owner();
    auth.accounts
        .register(
            "ops",
            "correct-horse-battery",
            Role::Operator,
            platformd::unix_now(),
        )
        .expect("operator");
    let api = api_with_auth(auth, dir);
    let (id, ()) = {
        let mut guard = api.auth.write().unwrap();
        let id = match guard
            .login("ops", "correct-horse-battery", platformd::unix_now())
            .expect("the proof pool is initialized")
        {
            LoginOutcome::Session(id) => id,
            other => panic!("expected a session, got {other:?}"),
        };
        (id, ())
    };
    let response = support::call(&api, with_cookie(request("GET", "/api/users"), &id));
    assert_eq!(response.status, 403, "user admin is owner-only");
    assert_json(&response);
}

#[test]
fn registries_api_is_empty_until_something_is_stored() {
    let dir = home("platformd-api-test", Some("api-registries"));
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/registries"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    assert_eq!(json(&response)["hosts"].as_array().map(Vec::len), Some(0));
}

#[test]
fn audit_api_records_what_happened() {
    let dir = home("platformd-api-test", Some("api-audit"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let _ = support::call(
        &api,
        json_request(
            "POST",
            "/api/users",
            r#"{"username":"audited","password":"correct-horse-battery"}"#,
            &id,
            &csrf,
        ),
    );
    let response = support::call(&api, with_cookie(request("GET", "/api/audit"), &id));
    assert_eq!(response.status, 200);
    assert_json(&response);
    let entries = json(&response)["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        entries.iter().any(|e| e["action"] == "created user"),
        "the create was audited: {entries:?}"
    );
}

fn member(name: &str, port: u16, kind: &str) -> String {
    let digest = "ab".repeat(32);
    let mut form = platformd::handler::appform::AppForm::blank();
    form.name = name.to_string();
    form.kind = kind.to_string();
    form.health = if kind == "web" { "http" } else { "tcp" }.to_string();
    form.mem = "256MiB".to_string();
    form.image = format!("example.com/a:1@sha256:{digest}");
    form.port = if kind == "job" {
        String::new()
    } else {
        port.to_string()
    };
    serde_json::json!({ "form": form, "env_text": "" }).to_string()
}

#[test]
fn the_deploy_form_api_offers_the_blank_form() {
    let dir = home("platformd-api-test", Some("api-deploy-form"));
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/deployments/new"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    let body = json(&response);
    assert!(body["blank"].is_object(), "a blank member form: {body}");
    assert_eq!(body["max_members"], 8, "the batch cap is published");
}

#[test]
fn a_deployment_is_created_from_json_and_committed() {
    let dir = committed_home("api-deploy-create");
    std::fs::remove_file(dir.join("apps.yaml")).ok();
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").unwrap();
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let body = format!(
        r#"{{"deployment":"storefront","members":[{},{}]}}"#,
        member("shop-web", 8101, "web"),
        member("shop-db", 5432, "service")
    );
    let response = support::call(
        &api,
        json_request("POST", "/api/deployments", &body, &id, &csrf),
    );
    assert_eq!(response.status, 201, "{}", response.body);
    assert_json(&response);
    let created = json(&response);
    assert_eq!(created["deployment"], "storefront");
    assert_eq!(created["apps"], 2);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).unwrap();
    assert!(yaml.contains("name: shop-web"), "{yaml}");
    assert!(yaml.contains("deployment: storefront"), "{yaml}");
}

#[test]
fn a_duplicate_deployment_name_is_refused() {
    let dir = committed_home("api-deploy-duplicate");
    std::fs::remove_file(dir.join("apps.yaml")).ok();
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let first = format!(
        r#"{{"deployment":"storefront","members":[{}]}}"#,
        member("shop-web", 8101, "web")
    );
    let created = support::call(
        &api,
        json_request("POST", "/api/deployments", &first, &id, &csrf),
    );
    assert_eq!(created.status, 201, "{}", created.body);

    let second = format!(
        r#"{{"deployment":"storefront","members":[{}]}}"#,
        member("shop-worker", 8102, "service")
    );
    let duplicate = support::call(
        &api,
        json_request("POST", "/api/deployments", &second, &id, &csrf),
    );
    assert_eq!(duplicate.status, 400, "{}", duplicate.body);
    assert_json(&duplicate);
    let msg = json(&duplicate)["fields"]["deployment"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(msg.contains("already exists"), "{msg}");
}

#[test]
fn a_deployment_with_no_apps_is_refused() {
    let dir = committed_home("api-deploy-empty");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/deployments",
            r#"{"deployment":"empty-one","members":[]}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 400);
    assert_json(&response);
    assert!(
        json(&response)["fields"].is_object(),
        "field problems come back structured: {}",
        response.body
    );
}

#[test]
fn the_palette_answers_json_for_the_shell() {
    let dir = committed_home("api-palette");
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let mut request = with_cookie(request("GET", "/api/palette"), &id);
    request.query.insert("q".into(), "apps".into());
    let response = support::call(&api, &request);
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    let body = json(&response);
    let rows = body["rows"].as_array().expect("rows");
    assert!(
        rows.iter()
            .any(|row| row["label"] == "Apps" && row["url"] == "/apps"),
        "the Apps page is a palette result: {body}"
    );
}

#[test]
fn an_env_file_reads_and_writes_through_json() {
    let dir = committed_home("api-env");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let saved = support::call(
        &api,
        json_request(
            "POST",
            "/api/apps/e2e-db/env",
            r#"{"content":"DATABASE_URL=postgres://localhost/db\n"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(json(&saved)["saved"], true);
    let read = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/e2e-db/env"), &id),
    );
    assert_eq!(read.status, 200, "{}", read.body);
    assert!(
        json(&read)["content"]
            .as_str()
            .unwrap_or_default()
            .contains("DATABASE_URL"),
        "the round trip keeps the value: {}",
        read.body
    );
}

#[test]
fn deleting_requires_the_name_echoed_back() {
    let dir = committed_home("api-delete");
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let wrong = support::call(
        &api,
        json_request(
            "DELETE",
            "/api/apps/e2e-web",
            r#"{"confirm":"other"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(wrong.status, 400, "a mismatched confirm is refused");
    let response = support::call(
        &api,
        json_request(
            "DELETE",
            "/api/apps/e2e-web",
            r#"{"confirm":"e2e-web"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).unwrap();
    assert!(!yaml.contains("name: e2e-web"), "the app is gone: {yaml}");
}

#[test]
fn the_app_form_reads_the_saved_declaration() {
    let dir = committed_home("api-app-form");
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/e2e-web/form"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(
        body["form"]["name"], "e2e-web",
        "the form carries the saved name: {body}"
    );
    assert_eq!(body["form"]["kind"], "web", "{body}");
}

#[test]
fn saving_an_app_form_keeps_the_name_and_port() {
    let dir = committed_home("api-app-save");
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let read = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/e2e-db/form"), &id),
    );
    assert_eq!(read.status, 200, "{}", read.body);
    let mut form = json(&read)["form"].clone();
    form["name"] = serde_json::json!("renamed");
    let body = serde_json::json!({ "form": form }).to_string();
    let refused = support::call(
        &api,
        json_request("PUT", "/api/apps/e2e-db", &body, &id, &csrf),
    );
    assert_eq!(refused.status, 400, "a rename is refused: {}", refused.body);

    let mut form = json(&read)["form"].clone();
    form["links"] = serde_json::json!("e2e-web");
    let body = serde_json::json!({ "form": form }).to_string();
    let saved = support::call(
        &api,
        json_request("PUT", "/api/apps/e2e-db", &body, &id, &csrf),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).unwrap();
    assert!(yaml.contains("links:"), "the link is committed: {yaml}");
}

#[test]
fn spec_api_reads_and_validates_the_document() {
    let dir = home("platformd-api-test", Some("api-spec"));
    let original = "apps: []\n";
    std::fs::write(dir.join("apps.yaml"), original).unwrap();
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);

    let read = support::call(&api, with_cookie(request("GET", "/api/spec"), &id));
    assert_eq!(read.status, 200, "{}", read.body);
    let body = json(&read);
    assert_eq!(body["yaml"], original);
    assert!(body["path"].as_str().unwrap().ends_with("apps.yaml"));

    let broken = support::call(
        &api,
        json_request("PUT", "/api/spec", r#"{"yaml":"apps: ["}"#, &id, &csrf),
    );
    assert_eq!(broken.status, 400, "{}", broken.body);
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).unwrap(),
        original
    );

    let saved = support::call(
        &api,
        json_request(
            "PUT",
            "/api/spec",
            r#"{"yaml":"apps: []\n# reviewed\n"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).unwrap(),
        "apps: []\n# reviewed\n"
    );
}

#[test]
fn backups_answer_json() {
    let dir = committed_home("api-backups");
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/backups"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    assert_json(&response);
    let body = json(&response);
    assert_eq!(
        body["rows"].as_array().map(Vec::len),
        Some(0),
        "rows is an array: {body}"
    );
}

fn api_with_config(
    dir: std::path::PathBuf,
    auth: platformd::auth::AuthState,
    config: &str,
) -> std::sync::Arc<platformd::context::Api> {
    std::sync::Arc::new(platformd::context::Api::new(
        platformd::runtime::config::Config::parse(config).expect("fixture: config parses"),
        dir,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        auth,
    ))
}

#[test]
fn backups_read_the_local_spec() {
    let dir = home("platformd-api-test", Some("api-backups-no-sync"));
    let digest = "cd".repeat(32);
    std::fs::write(
        dir.join("apps.yaml"),
        format!(
            "apps:\n\
            \x20 - name: nightly\n\
            \x20   image: example.com/a:1@sha256:{digest}\n\
            \x20   port: 8103\n\
            \x20   mem: 256MiB\n\
            \x20   volumes:\n\
            \x20     - name: data\n\
            \x20       path: /var/lib/data\n\
            \x20   backup:\n\
            \x20     hour: 3\n\
            \x20     keep: 7\n"
        ),
    )
    .expect("fixture: checkout apps.yaml");
    let config =
        "manage_systemd = false\n[spec]\npath = \"apps.yaml\"\n[paths]\nstate = \"state.json\"\n\
         snapshot = \"snapshot/status.json\"\n";
    let api = api_with_config(dir, owner(), config);
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/backups"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(body["rows"][0]["workload"], "nightly");
    assert_eq!(body["rows"][0]["hour"], 3);
    assert_eq!(body["rows"][0]["keep"], 7);
    assert_eq!(body["rows"][0]["volumes"][0], "data");
    assert_eq!(body["rows"][0]["archives"], 0);
}

#[test]
fn traces_are_kept_newest_first_and_capped() {
    let dir = home("platformd-api-test", Some("api-traces-ring"));
    let api = api_with_auth(owner(), dir);
    for n in 0..25 {
        api.record_trace(platformd::trace::Trace::begin(format!("op-{n}"), n));
    }
    let traces = api.traces();
    assert_eq!(
        traces.len(),
        20,
        "the ring keeps the last twenty operations"
    );
    assert_eq!(traces[0].op, "op-24", "newest first");
    assert_eq!(traces[19].op, "op-5");
}

#[test]
fn the_trace_endpoint_returns_the_ring() {
    let dir = home("platformd-api-test", Some("api-traces-endpoint"));
    let api = api_with_auth(owner(), dir);
    api.record_trace(platformd::trace::Trace::begin("deployment stop shop", 1).finish());
    let (id, _) = login(&api);
    let response = support::call(&api, with_cookie(request("GET", "/api/trace"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(body.as_array().map(Vec::len), Some(1));
    assert_eq!(body[0]["op"], "deployment stop shop");
    assert_eq!(body[0]["ok"], true);
}

#[test]
fn deploy_form_exposes_apps_and_deployments() {
    let dir = home("platformd-api-test", Some("deploy-form-context"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);

    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/deployments/new"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert!(body.get("used_ports").is_none());
    assert!(body.get("profiles").is_none());
    assert_eq!(body["existing_deployments"], serde_json::json!(["e2e"]));
    assert_eq!(body["existing_apps"].as_array().map(Vec::len), Some(3));
}

#[test]
fn compose_import_ignores_published_host_port_and_assigns_no_manual_slot() {
    let dir = home("platformd-api-test", Some("ports-tbl-reserved"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let compose_res = support::call(
        &api,
        json_request(
            "POST",
            "/api/deployments/import-compose",
            &serde_json::json!({
                "deployment": "demo",
                "yaml": "services:\n  web:\n    image: nginx:alpine\n    ports:\n      - \"8080:80\"\n"
            })
            .to_string(),
            &id,
            &csrf,
        ),
    );
    assert_eq!(compose_res.status, 200, "{}", compose_res.body);
    let compose_body = json(&compose_res);
    assert_eq!(compose_body["members"][0]["port"], "80");
}

#[test]
fn resolve_image_endpoint_passes_through_pinned_digest() {
    let dir = home("platformd-api-test", Some("resolve-image-pinned"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);
    let pinned = format!("example.com/app:1@sha256:{}", "ab".repeat(32));

    let response = support::call(
        &api,
        json_request(
            "POST",
            "/api/images/resolve",
            &serde_json::json!({ "image": pinned }).to_string(),
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(json(&response)["pinned"], pinned);
}

#[test]
fn create_deployment_accepts_optional_routes() {
    let dir = home("platformd-api-test", Some("deploy-with-routes"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let digest = "ab".repeat(32);

    let body = serde_json::json!({
        "deployment": "edge-demo",
        "members": [
            {
                "form": {
                    "name": "edge-web",
                    "kind": "web",
                    "health": "http",
                    "links": "",
                    "deployment": "edge-demo",
                    "profile": "go",
                    "image": format!("example.com/edge/web:1@sha256:{digest}"),
                    "port": "8105",
                    "mem": "64MiB",
                    "cpu": "0.25",
                    "idle_timeout": "10m",
                    "cold_start_budget": "15s",
                    "health_path": "/healthz",
                    "env_file": false,
                    "volumes": [],
                    "backup_hour": "",
                    "backup_keep": "",
                },
                "env_text": "",
            }
        ],
        "routes": [{ "name": "edge-web", "host": "demo.example.com" }]
    })
    .to_string();

    let response = support::call(
        &api,
        json_request("POST", "/api/deployments", &body, &id, &csrf),
    );
    assert_eq!(response.status, 201, "{}", response.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(yaml.contains("demo.example.com"), "route saved: {yaml}");
}

#[test]
fn same_origin_rejects_missing_or_mismatched_host() {
    let dir = home("platformd-api-test", Some("origin-check"));
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let mut missing_host = json_request("POST", "/api/reconcile", "{}", &id, &csrf);
    missing_host.headers.remove("host");
    let response = support::call(&api, missing_host);
    assert_eq!(
        response.status, 403,
        "missing host must fail closed: {}",
        response.body
    );

    let mut mismatch = json_request("POST", "/api/reconcile", "{}", &id, &csrf);
    mismatch
        .headers
        .insert("origin".into(), "https://evil.example".into());
    let response = support::call(&api, mismatch);
    assert_eq!(
        response.status, 403,
        "mismatched origin must fail: {}",
        response.body
    );
}

#[test]
fn saving_env_for_undeclared_app_is_refused() {
    let dir = home("platformd-api-test", Some("env-undeclared"));
    std::fs::write(dir.join("apps.yaml"), apps_yaml()).unwrap();
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let response = support::call(
        &api,
        json_request(
            "PUT",
            "/api/apps/ghost-app/env",
            r#"{"content":"KEY=val\n"}"#,
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 400, "{}", response.body);
    assert!(
        response.body.contains("no app named ghost-app"),
        "{}",
        response.body
    );
}
