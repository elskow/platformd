use crate::{App, Name};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct RenderedDocument<'a> {
    apps: Vec<RenderedApp<'a>>,
}

#[derive(Serialize)]
struct RenderedApp<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "is_web")]
    kind: &'a str,
    #[serde(skip_serializing_if = "is_http")]
    health: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    links: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deployment: Option<&'a str>,
    profile: &'a str,
    image: &'a str,
    port: u16,
    mem: String,
    cpu: f32,
    idle_timeout: String,
    cold_start_budget: String,
    health_path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    env_file: Option<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    env: &'a BTreeMap<String, String>,
    #[serde(skip_serializing_if = "slice_is_empty")]
    volumes: &'a [crate::Volume],
    #[serde(skip_serializing_if = "Option::is_none")]
    backup: Option<&'a crate::Backup>,
}

fn slice_is_empty<T>(slice: &[T]) -> bool {
    slice.is_empty()
}

fn is_web(kind: &&str) -> bool {
    *kind == "web"
}

fn is_http(health: &&str) -> bool {
    *health == "http"
}

fn render_one(app: &App) -> RenderedApp<'_> {
    RenderedApp {
        name: app.name.as_str(),
        kind: app.kind.label(),
        health: app.health.label(),
        links: app.links.iter().map(Name::as_str).collect(),
        deployment: app.deployment_name(),
        profile: app.profile.label(),
        image: app.image.as_str(),
        port: app.port.get(),
        mem: app.mem.to_string(),
        cpu: app.cpu,
        idle_timeout: app.idle_timeout.to_string(),
        cold_start_budget: app.cold_start_budget.to_string(),
        health_path: &app.health_path,
        env_file: app.env_file.as_deref(),
        env: &app.env,
        volumes: &app.volumes,
        backup: app.backup.as_ref(),
    }
}

pub fn render(apps: &[App]) -> String {
    let document = RenderedDocument {
        apps: apps.iter().map(render_one).collect(),
    };
    serde_yaml::to_string(&document).expect("App renders to YAML")
}

pub fn upsert(apps: &mut Vec<App>, app: App) {
    if let Some(existing) = apps.iter_mut().find(|other| other.name == app.name) {
        *existing = app;
    } else {
        apps.push(app);
    }
}

pub fn remove(apps: &mut Vec<App>, name: &Name) -> bool {
    let before = apps.len();
    apps.retain(|app| &app.name != name);
    apps.len() != before
}
