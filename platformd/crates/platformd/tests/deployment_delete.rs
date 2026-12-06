mod support;

#[path = "support/project_fixtures.rs"]
mod fixtures;

use platformd::transport::Response;
use support::{api_with_auth, call, home, json_request, login, owner};

const DIGEST: &str = "abababababababababababababababababababababababababababababababab";

fn seeded(tag: &str, extra: &str) -> std::path::PathBuf {
    let dir = home("platformd-deployment-delete", Some(tag));
    let yaml = format!(
        "apps:\n\
        \x20 - name: shop-web\n\
        \x20   profile: generic\n\
        \x20   image: example.com/shop/web@sha256:{DIGEST}\n\
        \x20   port: 8100\n\
        \x20   deployment: store\n\
        \x20   mem: 128MiB\n\
        \x20 - name: shop-db\n\
        \x20   kind: service\n\
        \x20   health: tcp\n\
        \x20   profile: generic\n\
        \x20   image: example.com/shop/db@sha256:{DIGEST}\n\
        \x20   port: 5432\n\
        \x20   deployment: store\n\
        \x20   mem: 128MiB\n\
        {extra}"
    );
    std::fs::write(dir.join("apps.yaml"), yaml).expect("fixture: seed apps.yaml");
    dir
}

fn remove(api: &std::sync::Arc<platformd::context::Api>, name: &str, confirm: &str) -> Response {
    let (id, csrf) = login(api);
    call(
        api,
        json_request(
            "DELETE",
            &format!("/api/deployments/{name}"),
            &format!("{{\"confirm\":\"{confirm}\"}}"),
            &id,
            &csrf,
        ),
    )
}

fn body(response: &Response) -> serde_json::Value {
    serde_json::from_str(&response.body)
        .unwrap_or_else(|error| panic!("{}: {error}", response.body))
}

#[test]
fn deleting_a_deployment_removes_every_member() {
    let dir = seeded(
        "members",
        "  - name: lone\n    profile: generic\n    image: example.com/shop/lone@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd\n    port: 8101\n    mem: 128MiB\n",
    );
    let api = api_with_auth(owner(), dir.clone());
    let response = remove(&api, "store", "store");

    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(body(&response)["apps"], 2);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(!yaml.contains("shop-web"), "the web app is gone: {yaml}");
    assert!(!yaml.contains("shop-db"), "the db is gone: {yaml}");
    assert!(yaml.contains("lone"), "the ungrouped app stays: {yaml}");
}

#[test]
fn the_confirm_name_must_match() {
    let dir = seeded("confirm", "");
    let api = api_with_auth(owner(), dir.clone());
    let before = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");

    let response = remove(&api, "store", "other");

    assert_eq!(response.status, 400, "{}", response.body);
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml"),
        before
    );
}

#[test]
fn an_unknown_deployment_is_refused() {
    let dir = seeded("unknown", "");
    let api = api_with_auth(owner(), dir);

    let response = remove(&api, "missing", "missing");

    assert_eq!(response.status, 400, "{}", response.body);
    assert!(
        response.body.contains("missing doesn't exist"),
        "{}",
        response.body
    );
}

#[test]
fn the_last_workload_is_kept() {
    let dir = seeded("last", "");
    let api = api_with_auth(owner(), dir.clone());
    let before = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");

    let response = remove(&api, "store", "store");

    assert_eq!(response.status, 400, "{}", response.body);
    assert!(
        response.body.contains("refusing to remove the last app"),
        "{}",
        response.body
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml"),
        before
    );
}

#[test]
fn a_dependent_outside_the_deployment_blocks_removal() {
    let dir = seeded(
        "dependent",
        "  - name: billing\n    profile: generic\n    image: example.com/shop/billing@sha256:efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef\n    port: 8101\n    mem: 128MiB\n    links: [shop-web]\n",
    );
    let api = api_with_auth(owner(), dir.clone());
    let before = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");

    let response = remove(&api, "store", "store");

    assert_eq!(response.status, 400, "{}", response.body);
    assert!(response.body.contains("shop-web"), "{}", response.body);
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml"),
        before
    );
}

#[test]
fn a_project_deployment_is_refused() {
    let dir = home("platformd-deployment-delete", Some("project"));
    fixtures::write_spec(&dir, &fixtures::local_apps(), &[fixtures::project()], &[]);
    fixtures::cached_apps(&dir);
    let api = api_with_auth(owner(), dir.clone());
    let before = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");

    let response = remove(&api, "prospectus", "prospectus");

    assert_eq!(response.status, 409, "{}", response.body);
    assert!(
        response.body.contains("defined by project prospectus"),
        "{}",
        response.body
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml"),
        before
    );
}

#[test]
fn deleting_a_routed_deployment_prunes_its_routes() {
    let dir = seeded(
        "routed",
        "  - name: lone\n    profile: generic\n    image: example.com/shop/lone@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd\n    port: 8101\n    mem: 128MiB\nroutes:\n  - name: shop-web\n    host: shop.example.com\n  - name: lone\n",
    );
    let api = api_with_auth(owner(), dir.clone());
    let response = remove(&api, "store", "store");

    assert_eq!(response.status, 200, "{}", response.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(!yaml.contains("shop-web"), "{}", yaml);
    assert!(!yaml.contains("shop.example.com"), "route pruned: {yaml}");
    assert!(yaml.contains("lone"), "unrelated route preserved: {yaml}");
}

#[test]
fn deleting_the_last_local_deployment_is_allowed_when_projects_exist() {
    let dir = home("platformd-deployment-delete", Some("last-with-project"));
    fixtures::write_spec(
        &dir,
        &[fixtures::local_apps()
            .into_iter()
            .map(|mut app| {
                app.deployment = Some(platform_domain::Name::new("store").unwrap());
                app
            })
            .next()
            .unwrap()],
        &[fixtures::project()],
        &[],
    );
    let api = api_with_auth(owner(), dir.clone());

    let response = remove(&api, "store", "store");

    assert_eq!(response.status, 200, "{}", response.body);
    let yaml = std::fs::read_to_string(dir.join("apps.yaml")).expect("apps.yaml");
    assert!(yaml.contains("prospectus"), "project remains: {yaml}");
}
