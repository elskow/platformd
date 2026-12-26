use platform_domain::{remove_app, render, upsert, App};
use platformd::handler::appform::AppForm;

#[test]
fn form_round_trips_through_yaml() {
    let yaml = "apps:\n- name: go-hello\n  profile: go\n  image: localhost/tiny-app:2@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5\n  port: 8101\n";
    let forms = AppForm::from_yaml(yaml).expect("parse");
    assert_eq!(forms.len(), 1);
    let (name, form) = &forms[0];
    assert_eq!(name, "go-hello");
    assert_eq!(form.port, "8101");
    assert_eq!(form.profile, "go");
    assert_eq!(form.mem, "64MiB");
    assert_eq!(form.idle_timeout, "600s");
}

#[test]
fn form_round_trip_preserves_backup() {
    let yaml = "apps:\n- name: go-hello\n  profile: go\n  image: localhost/tiny-app:2@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5\n  port: 8101\n  backup:\n    hour: 3\n    keep: 2\n";
    let forms = AppForm::from_yaml(yaml).unwrap();
    let form = &forms[0].1;
    assert_eq!(form.backup_hour, "3");
    assert_eq!(form.backup_keep, "2");
    let app = form.to_app().expect("valid");
    let backup = app.backup.expect("backup preserved");
    assert_eq!(backup.hour, 3);
    assert_eq!(backup.keep, 2);
}

#[test]
fn rejects_unpinned_image() {
    let mut form = valid_form();
    form.image = "localhost/tiny-app:2".into();
    assert!(form.to_app().is_err());
}

#[test]
fn rejects_bad_port() {
    let mut form = valid_form();
    form.port = "90".into();
    assert!(form.to_app().is_err());
}

#[test]
fn rejects_bad_name() {
    let mut form = valid_form();
    form.name = "Go_Hello".into();
    assert!(form.to_app().is_err());
}

#[test]
fn rejects_an_invalid_link_name() {
    let mut form = valid_form();
    form.links = "Bad Link!".into();
    assert!(form.to_app().is_err());
}

#[test]
fn rejects_a_zero_backup_keep() {
    let mut form = valid_form();
    form.backup_hour = "3".into();
    form.backup_keep = "0".into();
    let err = form.to_app().expect_err("keep must be >= 1");
    assert!(err.to_string().contains("keep"), "{err}");
}
#[test]
fn decoder_collects_every_field_error() {
    let mut form = valid_form();
    form.port = "abc".into();
    form.image = "redis:7".into();
    form.mem = "xx".into();
    let errors = form.to_app().expect_err("three bad fields");
    let fields = errors
        .0
        .iter()
        .map(|error| error.field.as_str())
        .collect::<Vec<_>>();
    assert_eq!(fields, ["port", "image", "mem"]);
}

#[test]
fn rendered_yaml_parses_back() {
    let form = valid_form();
    let app = form.to_app().unwrap();
    let raw = render(&[app]);
    let forms = AppForm::from_yaml(&raw).expect("rendered yaml must re-parse");
    assert_eq!(forms[0].0, "test-app");
    assert_eq!(forms[0].1.profile, "python");
}

#[test]
fn remove_and_replace() {
    let mut apps = parse_two();
    let replacement = apps[0].clone();
    upsert(&mut apps, replacement);
    assert_eq!(apps.len(), 2);
    assert!(remove_app(
        &mut apps,
        &platform_domain::Name::new("beta").unwrap()
    ));
    assert_eq!(apps.len(), 1);
}

fn parse_two() -> Vec<App> {
    platform_domain::parse(
        "apps:\n- name: alpha\n  profile: go\n  image: localhost/tiny-app:2@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5\n  port: 8101\n- name: beta\n  profile: go\n  image: localhost/tiny-app:2@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5\n  port: 8102\n",
    )
    .expect("parse")
}

fn valid_form() -> AppForm {
    AppForm {
        name: "test-app".into(),
        kind: "web".into(),
        health: "http".into(),
        links: String::new(),
        deployment: String::new(),
        profile: "python".into(),
        image: "docker.io/library/python:3.12-slim@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5".into(),
        port: "8102".into(),
        target_port: String::new(),
        command: String::new(),
        mem: "128MiB".into(),
        cpu: "0.25".into(),
        idle_timeout: "10m".into(),
        cold_start_budget: "15s".into(),
        health_path: "/healthz".into(),
        env_file: false,
        volumes: vec![],
        backup_hour: String::new(),
        backup_keep: String::new(),
    }
}

#[test]
fn reports_multiple_field_errors_at_once() {
    let mut form = valid_form();
    form.kind = "job".into();
    form.health = "http".into();
    form.mem = "32MiB".into();
    form.image = "localhost/unpinned:latest".into();

    let errors = form
        .to_app()
        .expect_err("expected multiple validation errors");
    let keys: Vec<&str> = errors.0.iter().map(|e| e.field.as_str()).collect();
    assert!(
        keys.contains(&"health"),
        "missing health mismatch: {errors:?}"
    );
    assert!(
        keys.contains(&"mem"),
        "missing memory floor error: {errors:?}"
    );
    assert!(
        keys.contains(&"image"),
        "missing image digest error: {errors:?}"
    );
}
