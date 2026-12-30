mod support;

#[path = "support/project_fixtures.rs"]
mod fixtures;

use fixtures::{cached_apps, linked_apps, local_apps, project, write_spec, DIGEST, PRIVATE_KEY};
use support::{
    api_with_auth, home, json_request, login, owner, request, request_with_cookie_and_form,
    with_cookie, with_csrf_header,
};

fn json(response: &platformd::transport::Response) -> serde_json::Value {
    assert_eq!(
        response.content_type, "application/json",
        "every /api response is JSON: {}",
        response.body
    );
    serde_json::from_str(&response.body)
        .unwrap_or_else(|error| panic!("{}: {error}", response.body))
}

fn put_spec(
    api: &std::sync::Arc<platformd::context::Api>,
    id: &str,
    csrf: &str,
    yaml: &str,
) -> platformd::transport::Response {
    let body = serde_json::json!({ "yaml": yaml }).to_string();
    support::call(api, json_request("PUT", "/api/spec", &body, id, csrf))
}

#[test]
fn spec_api_round_trips_projects_and_rejects_invalid_fleets() {
    let dir = home("platformd-projects-api-test", Some("spec"));
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").expect("fixture: empty spec");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let yaml = "apps: []\nprojects:\n  - name: prospectus\n    repo: acme/prospectus\n    branch: main\n    path: deploy\n    quota_mib: 256\n    quota_apps: 3\n";
    let saved = put_spec(&api, &id, &csrf, yaml);
    assert_eq!(saved.status, 200, "{}", saved.body);
    let read = support::call(&api, with_cookie(request("GET", "/api/spec"), &id));
    assert_eq!(json(&read)["yaml"], yaml, "the projects block round-trips");

    let bad_repo = yaml.replace("acme/prospectus", "prospectus");
    let response = put_spec(&api, &id, &csrf, &bad_repo);
    assert_eq!(response.status, 400, "{}", response.body);
    assert!(response.body.contains("owner/name"), "{}", response.body);

    let over_budget = "apps: []\nprojects:\n  - name: alpha\n    repo: acme/alpha\n    branch: main\n    quota_mib: 1024\n    quota_apps: 4\n  - name: beta\n    repo: acme/beta\n    branch: main\n    quota_mib: 1024\n    quota_apps: 4\n";
    let response = put_spec(&api, &id, &csrf, over_budget);
    assert_eq!(response.status, 400, "{}", response.body);
    assert!(response.body.contains("budget"), "{}", response.body);

    let unknown_route = "apps: []\nprojects:\n  - name: prospectus\n    repo: acme/prospectus\n    branch: main\nroutes:\n  - name: ghost-web\n";
    let response = put_spec(&api, &id, &csrf, unknown_route);
    assert_eq!(response.status, 400, "{}", response.body);
    assert!(
        response.body.contains("not a known app"),
        "{}",
        response.body
    );
}

#[test]
fn routes_api_upserts_and_removes_without_touching_the_rest() {
    let dir = home("platformd-projects-api-test", Some("routes"));
    let initial = write_spec(&dir, &local_apps(), &[project()], &[]);
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);

    let body = serde_json::json!({ "host": "hello.example.com" }).to_string();
    let saved = support::call(
        &api,
        json_request("PUT", "/api/routes/go-hello", &body, &id, &csrf),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);

    let list = support::call(&api, with_cookie(request("GET", "/api/routes"), &id));
    assert_eq!(list.status, 200, "{}", list.body);
    let body = json(&list);
    let rows = body["routes"].as_array().expect("routes");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "go-hello");
    assert_eq!(rows[0]["host"], "hello.example.com");
    assert_eq!(rows[0]["url"], "https://hello.example.com");
    assert_eq!(rows[0]["configured"], true);

    let after = std::fs::read_to_string(dir.join("apps.yaml")).expect("spec");
    assert_eq!(
        after.split("routes:").next(),
        Some(initial.as_str()),
        "apps and projects stay byte-identical"
    );

    let removed = support::call(
        &api,
        json_request("DELETE", "/api/routes/go-hello", "", &id, &csrf),
    );
    assert_eq!(removed.status, 200, "{}", removed.body);
    let after_disable = support::call(&api, with_cookie(request("GET", "/api/routes"), &id));
    assert_eq!(
        json(&after_disable)["routes"].as_array().expect("routes").len(),
        0,
        "DELETE disables auto-route for go-hello"
    );
    assert!(
        std::fs::read_to_string(dir.join("apps.yaml"))
            .expect("spec")
            .contains("disabled: true")
    );

    let saved = support::call(
        &api,
        json_request("PUT", "/api/routes/go-hello", "{}", &id, &csrf),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    let list = support::call(&api, with_cookie(request("GET", "/api/routes"), &id));
    let body = json(&list);
    assert_eq!(body["routes"][0]["host"], "go-hello.helmyl.com");
    assert_eq!(body["routes"][0]["url"], "https://go-hello.helmyl.com");
}

#[test]
fn app_detail_reports_required_and_missing_env_names() {
    let dir = home("platformd-projects-api-test", Some("detail"));
    write_spec(&dir, &local_apps(), &[project()], &[]);
    cached_apps(&dir);
    std::fs::create_dir_all(dir.join(".config/apps")).expect("fixture: env dir");
    std::fs::write(
        dir.join(".config/apps/prospectus-web.env"),
        "DATABASE_URL=postgres://user:secret@db/app\n",
    )
    .expect("fixture: env file");
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);

    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/prospectus-web"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        !response.body.contains("secret"),
        "values never leave the host: {}",
        response.body
    );
    let body = json(&response);
    assert_eq!(body["origin"], "project");
    assert_eq!(body["project"], "prospectus");
    assert_eq!(
        body["required_env"],
        serde_json::json!(["DATABASE_URL", "STRIPE_KEY"])
    );
    assert_eq!(body["missing_env"], serde_json::json!(["STRIPE_KEY"]));

    let list = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    let body = json(&list);
    let members = body["deployments"][0]["members"]
        .as_array()
        .expect("deployment members");
    assert_eq!(members[0]["name"], "prospectus-web");
    assert_eq!(members[0]["origin"], "project");
    assert_eq!(members[0]["project"], "prospectus");
    assert_eq!(body["ungrouped"][0]["origin"], "local");
    assert!(body["ungrouped"][0].get("project").is_none());
}

#[test]
fn project_preview_returns_errors_without_network() {
    let dir = home("platformd-projects-api-test", Some("preview"));
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").expect("fixture: empty spec");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let body = serde_json::json!({
        "name": "prospectus",
        "repo": "acme/prospectus",
        "branch": "main",
        "path": "deploy",
    })
    .to_string();
    let response = support::call(
        &api,
        json_request("POST", "/api/projects/preview", &body, &id, &csrf),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(
        body["apps"].as_array().map(Vec::len),
        Some(0),
        "no apps are derived without GitHub: {body}"
    );
    let errors = body["errors"].as_array().expect("errors");
    assert!(
        errors
            .iter()
            .any(|error| error.as_str().is_some_and(|text| text.contains("GitHub"))),
        "{body}"
    );
}

#[test]
fn project_apps_refuse_direct_edits() {
    let dir = home("platformd-projects-api-test", Some("owned"));
    write_spec(&dir, &local_apps(), &[project()], &[]);
    cached_apps(&dir);
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let body = serde_json::json!({ "form": { "name": "prospectus-web" } }).to_string();
    let put = support::call(
        &api,
        json_request("PUT", "/api/apps/prospectus-web", &body, &id, &csrf),
    );
    assert_eq!(put.status, 409, "{}", put.body);
    assert!(
        put.body.contains("defined by project prospectus"),
        "{}",
        put.body
    );

    let post = support::call(
        &api,
        json_request("POST", "/api/apps/prospectus-web/form", &body, &id, &csrf),
    );
    assert_eq!(post.status, 409, "{}", post.body);
    assert!(post.body.contains("defined by project"), "{}", post.body);

    let web = with_csrf_header(
        request_with_cookie_and_form(
            "POST",
            "/apps/prospectus-web/update",
            &id,
            "name=prospectus-web",
        ),
        &csrf,
    );
    let web = support::call(&api, web);
    assert_eq!(web.status, 409, "{}", web.body);
    assert!(web.body.contains("defined by project"), "{}", web.body);

    let form = support::call(
        &api,
        with_cookie(request("GET", "/api/apps/prospectus-web/form"), &id),
    );
    assert_eq!(form.status, 200, "{}", form.body);
    assert_eq!(json(&form)["project"], "prospectus");

    let delete = support::call(
        &api,
        json_request(
            "DELETE",
            "/api/apps/prospectus-web",
            "{\"confirm\":\"prospectus-web\"}",
            &id,
            &csrf,
        ),
    );
    assert_eq!(delete.status, 409, "{}", delete.body);
    assert!(
        delete.body.contains("defined by project"),
        "{}",
        delete.body
    );
}

#[test]
fn removing_a_project_with_local_links_is_refused_and_leaves_the_file_alone() {
    let dir = home("platformd-projects-api-test", Some("remove"));
    let initial = write_spec(&dir, &linked_apps(), &[project()], &[]);
    cached_apps(&dir);
    let body = serde_json::json!({ "confirm": "prospectus" }).to_string();

    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);
    let refused = support::call(
        &api,
        json_request("DELETE", "/api/projects/prospectus", &body, &id, &csrf),
    );
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).expect("spec"),
        initial,
        "a refused delete changes nothing"
    );
    assert!(dir.join("projects/prospectus.json").exists());

    write_spec(&dir, &local_apps(), &[project()], &[]);
    let removed = support::call(
        &api,
        json_request("DELETE", "/api/projects/prospectus", &body, &id, &csrf),
    );
    assert_eq!(removed.status, 200, "{}", removed.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("spec");
    assert!(!yaml.contains("projects:"), "{yaml}");
    assert!(!dir.join("projects/prospectus.json").exists());
    assert!(!dir.join("projects/prospectus.status.json").exists());
}

#[test]
fn creating_a_project_appends_only_the_project_entry() {
    let dir = home("platformd-projects-api-test", Some("create"));
    let apps = local_apps();
    write_spec(&dir, &apps, &[], &[]);
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);

    let body = serde_json::json!({
        "name": "prospectus",
        "repo": "acme/prospectus",
        "branch": "main",
        "path": "deploy",
        "quota_mib": 256,
        "quota_apps": 3,
    })
    .to_string();
    let created = support::call(
        &api,
        json_request("POST", "/api/projects", &body, &id, &csrf),
    );
    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!(json(&created)["created"], "prospectus");

    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("spec");
    let fleet = platform_domain::parse_fleet(&yaml).expect("the written fleet parses");
    assert_eq!(fleet.apps.len(), apps.len(), "local apps are untouched");
    assert_eq!(fleet.apps[0].name, apps[0].name);
    assert_eq!(fleet.projects.len(), 1);
    assert_eq!(fleet.projects[0].name.as_str(), "prospectus");
    assert_eq!(fleet.projects[0].quota_mib, Some(256));
    assert_eq!(fleet.routes.len(), 0);
}

#[test]
fn github_settings_never_echo_the_private_key() {
    let dir = home("platformd-projects-api-test", Some("github"));
    std::fs::write(dir.join("apps.yaml"), "apps: []\n").expect("fixture: empty spec");
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/github/settings"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(body["configured"], false);
    assert!(body["app_id"].is_null());
    assert!(!response.body.contains("private_key"));

    let installations = support::call(
        &api,
        with_cookie(request("GET", "/api/github/installations"), &id),
    );
    assert_eq!(installations.status, 400, "{}", installations.body);
    assert!(
        installations.body.contains("not configured"),
        "{}",
        installations.body
    );

    let save = serde_json::json!({
        "app_id": 4242,
        "slug": "platformd-test",
        "private_key": PRIVATE_KEY,
    })
    .to_string();
    let saved = support::call(
        &api,
        json_request("PUT", "/api/github/settings", &save, &id, &csrf),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(json(&saved)["saved"], true);

    let response = support::call(
        &api,
        with_cookie(request("GET", "/api/github/settings"), &id),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(body["configured"], true);
    assert_eq!(body["app_id"], 4242);
    assert_eq!(body["slug"], "platformd-test");
    assert_eq!(
        body["install_url"],
        "https://github.com/apps/platformd-test/installations/new"
    );
    assert!(!response.body.contains("private_key"));
    assert!(!response.body.contains("PRIVATE KEY"));
}

#[test]
fn project_list_reports_quota_headroom_and_cache_state() {
    let dir = home("platformd-projects-api-test", Some("list"));
    write_spec(&dir, &local_apps(), &[project()], &[]);
    cached_apps(&dir);
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let response = support::call(&api, with_cookie(request("GET", "/api/projects"), &id));
    assert_eq!(response.status, 200, "{}", response.body);
    let body = json(&response);
    assert_eq!(body["limits"]["budget_mib"], 1536);
    assert_eq!(body["limits"]["max_apps"], 24);
    assert_eq!(body["local_headroom"]["mib"], 1280);
    assert_eq!(body["local_headroom"]["apps"], 21);
    let project = &body["projects"][0];
    assert_eq!(project["name"], "prospectus");
    assert_eq!(project["repo"], "acme/prospectus");
    assert_eq!(project["branch"], "main");
    assert_eq!(project["path"], "deploy");
    assert_eq!(
        project["quota"],
        serde_json::json!({ "mib": 256, "apps": 3 })
    );
    assert_eq!(project["status"]["state"], "ready");
    assert_eq!(
        project["status"]["commit"],
        "0123456789abcdef0123456789abcdef01234567"
    );
    assert_eq!(project["apps"][0]["name"], "prospectus-web");
    assert_eq!(project["apps"][0]["kind"], "web");
    assert_eq!(project["apps"][0]["port"], 8080);
    assert_eq!(
        project["apps"][0]["image"],
        format!("ghcr.io/acme/web@sha256:{DIGEST}")
    );
    assert_eq!(
        project["routed"],
        serde_json::json!([{ "name": "prospectus-web", "host": "prospectus-web.helmyl.com" }])
    );

    let one = support::call(
        &api,
        with_cookie(request("GET", "/api/projects/prospectus"), &id),
    );
    assert_eq!(one.status, 200, "{}", one.body);
    assert_eq!(json(&one)["name"], "prospectus");

    let missing = support::call(
        &api,
        with_cookie(request("GET", "/api/projects/absent"), &id),
    );
    assert_eq!(missing.status, 404, "{}", missing.body);

    let sync = support::call(
        &api,
        json_request("POST", "/api/projects/prospectus/sync", "{}", &id, &csrf),
    );
    assert_eq!(sync.status, 202, "{}", sync.body);
    assert_eq!(json(&sync)["accepted"], true);
}

#[test]
fn removing_a_routed_project_prunes_its_routes() {
    let dir = home("platformd-projects-api-test", Some("remove-routed-project"));
    write_spec(
        &dir,
        &local_apps(),
        &[project()],
        &[
            platform_domain::RouteSource {
                name: platform_domain::Name::new("prospectus-web").unwrap(),
                host: None,
                disabled: false,
            },
            platform_domain::RouteSource {
                name: platform_domain::Name::new("go-hello").unwrap(),
                host: None,
                disabled: false,
            },
        ],
    );
    cached_apps(&dir);
    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);

    let response = support::call(
        &api,
        json_request(
            "DELETE",
            "/api/projects/prospectus",
            "{\"confirm\":\"prospectus\"}",
            &id,
            &csrf,
        ),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(
        !yaml.contains("prospectus-web"),
        "project route pruned: {yaml}"
    );
    assert!(yaml.contains("go-hello"), "local route stays: {yaml}");
}

#[test]
fn console_apps_includes_pending_projects_and_honest_routes() {
    let dir = home("platformd-projects-api-test", Some("apps-pending-project"));
    write_spec(&dir, &local_apps(), &[project()], &[]);
    let api = api_with_auth(owner(), dir);
    let (id, _) = login(&api);

    let list = support::call(&api, with_cookie(request("GET", "/api/apps"), &id));
    assert_eq!(list.status, 200, "{}", list.body);
    let body = json(&list);
    let deployments = body["deployments"].as_array().expect("deployments");
    assert_eq!(deployments.len(), 1);
    assert_eq!(deployments[0]["name"], "prospectus");
    assert_eq!(deployments[0]["project"]["state"], "pending");
    assert_eq!(body["ungrouped"][0]["routed"], true);
    assert_eq!(
        body["ungrouped"][0]["url"],
        "https://go-hello.helmyl.com"
    );
}

#[test]
fn github_status_and_keyless_update_and_palette_work() {
    let dir = home("platformd-projects-api-test", Some("github-status-palette"));
    write_spec(&dir, &local_apps(), &[project()], &[]);
    let api = api_with_auth(owner(), dir);
    let (id, csrf) = login(&api);

    let save = serde_json::json!({
        "app_id": 4242,
        "slug": "platformd-test",
        "private_key": PRIVATE_KEY,
    })
    .to_string();
    assert_eq!(
        support::call(
            &api,
            json_request("PUT", "/api/github/settings", &save, &id, &csrf)
        )
        .status,
        200
    );

    let update_without_key = serde_json::json!({
        "app_id": 5151,
        "slug": "platformd-next",
    })
    .to_string();
    let updated = support::call(
        &api,
        json_request(
            "PUT",
            "/api/github/settings",
            &update_without_key,
            &id,
            &csrf,
        ),
    );
    assert_eq!(updated.status, 200, "{}", updated.body);

    let status = support::call(&api, with_cookie(request("GET", "/api/github/status"), &id));
    assert_eq!(status.status, 200, "{}", status.body);
    assert_eq!(json(&status)["configured"], true);
    assert_eq!(json(&status)["has_installation"], false);

    let palette = support::call(&api, with_cookie(request("GET", "/api/palette"), &id));
    assert_eq!(palette.status, 200, "{}", palette.body);
    let palette_json = json(&palette);
    let labels: Vec<&str> = palette_json["rows"]
        .as_array()
        .expect("palette rows")
        .iter()
        .filter_map(|row| row["label"].as_str())
        .collect();
    assert!(labels.contains(&"Connect repository"), "{labels:?}");
    assert!(labels.contains(&"GitHub App"), "{labels:?}");
}

#[test]
fn updating_project_components_rerenders_cache_without_rebuild() {
    let dir = home("platformd-projects-api-test", Some("update-components"));
    let mut proj = project();
    proj.quota_mib = Some(512);
    write_spec(&dir, &local_apps(), &[proj], &[]);
    let cache = platformd::runtime::projects::Cache::new(dir.join("projects"));
    let raw_contract = serde_json::json!({
        "version": 1,
        "apps": {
            "web": {
                "image": format!("ghcr.io/acme/web@sha256:{DIGEST}")
            }
        }
    });
    cache
        .write(
            &platform_domain::Name::new("prospectus").unwrap(),
            &platformd::runtime::projects::CachedProject {
                contract: raw_contract,
                pinned_images: std::collections::BTreeMap::from([(
                    "web".to_string(),
                    format!("ghcr.io/acme/web@sha256:{DIGEST}"),
                )]),
                apps_yaml: "apps: []\n".to_string(),
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
                nar_hash: None,
                evaluated_at: 1_700_000_000,
            },
        )
        .expect("seed cache");

    let api = api_with_auth(owner(), dir.clone());
    let (id, csrf) = login(&api);

    let update_body = serde_json::json!({
        "components": {
            "web": { "mem": "256MiB", "cpu": 0.75 }
        }
    })
    .to_string();
    let resp = support::call(
        &api,
        json_request(
            "PUT",
            "/api/projects/prospectus",
            &update_body,
            &id,
            &csrf,
        ),
    );
    assert_eq!(resp.status, 200, "{}", resp.body);

    let cached = cache
        .read(&platform_domain::Name::new("prospectus").unwrap())
        .expect("read cache")
        .expect("cached project");
    let apps = platform_domain::parse(&cached.apps_yaml).expect("parse updated apps_yaml");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].mem.mib_value(), 256);
    assert!((apps[0].cpu - 0.75).abs() < f32::EPSILON);

    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(yaml.contains("components:"), "{yaml}");
    assert!(yaml.contains("256MiB"), "{yaml}");
}
