use crate::app::default_health;
use crate::{App, ComponentOverrides, Host, Name, ProjectSource, RouteSource};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct RenderedDocument<'a> {
    apps: Vec<RenderedApp<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    projects: Vec<RenderedProject<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    routes: Vec<RenderedRoute<'a>>,
}

#[derive(Serialize)]
struct RenderedApp<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "is_web")]
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    health: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    links: Vec<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    link_aliases: &'a BTreeMap<Name, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deployment: Option<&'a str>,
    image: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(skip_serializing_if = "slice_is_empty")]
    command: &'a [String],
    mem: String,
    cpu: f32,
    idle_timeout: String,
    cold_start_budget: String,
    #[serde(skip_serializing_if = "is_false")]
    always_on: bool,
    health_path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    env_file: Option<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    env: &'a BTreeMap<String, String>,
    #[serde(skip_serializing_if = "slice_is_empty")]
    required_env: &'a [String],
    #[serde(skip_serializing_if = "slice_is_empty")]
    volumes: &'a [crate::Volume],
    #[serde(skip_serializing_if = "Option::is_none")]
    backup: Option<&'a crate::Backup>,
}

#[derive(Serialize)]
struct RenderedProject<'a> {
    name: &'a str,
    repo: &'a str,
    branch: &'a str,
    #[serde(skip_serializing_if = "str_is_empty")]
    path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    quota_mib: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quota_apps: Option<usize>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    components: &'a BTreeMap<String, ComponentOverrides>,
}

#[derive(Serialize)]
struct RenderedRoute<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    host: Option<&'a str>,
    #[serde(skip_serializing_if = "is_false")]
    disabled: bool,
}

fn slice_is_empty<T>(slice: &[T]) -> bool {
    slice.is_empty()
}

fn str_is_empty(value: &&str) -> bool {
    value.is_empty()
}

fn is_web(kind: &&str) -> bool {
    *kind == "web"
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if passes fields by reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

fn render_one(app: &App) -> RenderedApp<'_> {
    let health = if app.health == default_health(app.kind, app.port) {
        None
    } else {
        Some(app.health.label())
    };
    RenderedApp {
        name: app.name.as_str(),
        kind: app.kind.label(),
        health,
        links: app.links.iter().map(Name::as_str).collect(),
        link_aliases: &app.link_aliases,
        deployment: app.deployment_name(),
        image: app.image.as_str(),
        port: app.port,
        command: &app.command,
        mem: app.mem.to_string(),
        cpu: app.cpu,
        idle_timeout: app.idle_timeout.to_string(),
        cold_start_budget: app.cold_start_budget.to_string(),
        always_on: app.always_on,
        health_path: &app.health_path,
        env_file: app.env_file.as_deref(),
        env: &app.env,
        required_env: &app.required_env,
        volumes: &app.volumes,
        backup: app.backup.as_ref(),
    }
}

fn render_project(project: &ProjectSource) -> RenderedProject<'_> {
    RenderedProject {
        name: project.name.as_str(),
        repo: project.repo.as_str(),
        branch: &project.branch,
        path: &project.path,
        quota_mib: project.quota_mib,
        quota_apps: project.quota_apps,
        components: &project.components,
    }
}

fn render_route(route: &RouteSource) -> RenderedRoute<'_> {
    RenderedRoute {
        name: route.name.as_str(),
        host: route.host.as_ref().map(Host::as_str),
        disabled: route.disabled,
    }
}

pub fn render(apps: &[App]) -> String {
    render_fleet(apps, &[], &[])
}

pub fn render_fleet(apps: &[App], projects: &[ProjectSource], routes: &[RouteSource]) -> String {
    let document = RenderedDocument {
        apps: apps.iter().map(render_one).collect(),
        projects: projects.iter().map(render_project).collect(),
        routes: routes.iter().map(render_route).collect(),
    };
    serde_yaml::to_string(&document).unwrap_or_default()
}

pub fn upsert(apps: &mut Vec<App>, app: App) {
    match apps.iter().position(|existing| existing.name == app.name) {
        Some(index) => apps[index] = app,
        None => apps.push(app),
    }
}

pub fn remove(apps: &mut Vec<App>, name: &Name) -> Option<App> {
    let index = apps.iter().position(|existing| &existing.name == name)?;
    Some(apps.remove(index))
}
