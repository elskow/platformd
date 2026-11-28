use platform_control::appform::{self, AppForm, YamlApp};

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
    let app = form.to_yaml_app().expect("valid");
    let backup = app.backup.expect("backup preserved");
    assert_eq!(backup.hour, 3);
    assert_eq!(backup.keep, 2);
}

#[test]
fn rejects_unpinned_image() {
    let mut form = valid_form();
    form.image = "localhost/tiny-app:2".into();
    assert!(form.to_yaml_app().is_err());
}

#[test]
fn rejects_bad_port() {
    let mut form = valid_form();
    form.port = "90".into();
    assert!(form.to_yaml_app().is_err());
}

#[test]
fn rejects_bad_name() {
    let mut form = valid_form();
    form.name = "Go_Hello".into();
    assert!(form.to_yaml_app().is_err());
}

#[test]
fn rendered_yaml_parses_back() {
    let form = valid_form();
    let app = form.to_yaml_app().unwrap();
    let raw = appform::render_yaml(&[app]);
    let forms = AppForm::from_yaml(&raw).expect("rendered yaml must re-parse");
    assert_eq!(forms[0].0, "test-app");
    assert_eq!(forms[0].1.profile, "python");
}

#[test]
fn remove_and_replace() {
    let mut apps = vec![yaml_app("a", 8101), yaml_app("b", 8102)];
    appform::replace_or_insert(&mut apps, yaml_app("a", 8101));
    assert_eq!(apps.len(), 2);
    assert!(appform::remove_named(&mut apps, "b"));
    assert_eq!(apps.len(), 1);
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

fn yaml_app(name: &str, port: u16) -> YamlApp {
    YamlApp {
        name: name.into(),
        kind: "web".into(),
        health: "http".into(),
        links: vec![],
        deployment: None,
        profile: "go".into(),
        image: "localhost/tiny-app:2@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5".into(),
        port,
        mem: Some("64MiB".into()),
        cpu: Some(0.25),
        idle_timeout: Some("600s".into()),
        cold_start_budget: Some("15s".into()),
        health_path: Some("/healthz".into()),
        env_file: None,
        volumes: vec![],
        backup: None,
    }
}
