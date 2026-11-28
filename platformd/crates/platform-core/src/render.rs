//! The apps.yaml writer: the only serializer for the spec file, so the
//! console and the hand editor share exact bytes.
//!
//! The rendered shape keeps the historical field order and omissions (default
//! kind and health stay out), and scalar values normalize through their parsed
//! forms — `10m` renders as `600s`, `1GiB` as `1024MiB` — because the renderer
//! sees typed values, not the original strings.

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

/// Replace the app with the same name, or append it. Console saves must not
/// lose fields the form does not edit, so the caller copies `env` forward.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::parse;

    const SPEC: &str = "apps:\n- name: shop-web\n  links:\n  - shop-db\n  deployment: shop\n  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n- name: shop-db\n  kind: service\n  health: tcp\n  deployment: shop\n  profile: generic\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n- name: nightly\n  kind: job\n  health: none\n  profile: python\n  image: ghcr.io/x/c@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n  port: 9000\n  mem: 256MiB\n  cpu: 1.0\n";

    #[test]
    fn render_matches_the_historical_bytes() {
        let apps = parse(SPEC).expect("fixture parses");
        let out = render(&apps);
        // A full app renders byte-identical to the old codec: same order,
        // same skips, same nested blocks.
        let web = out
            .split("- name: shop-db")
            .next()
            .expect("shop-web renders first");
        assert_eq!(
            web,
            "apps:\n- name: shop-web\n  links:\n  - shop-db\n  deployment: shop\n  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n"
        );
        // A minimal app gains its defaults, exactly as the old form plus
        // render did on save: the form filled them, the renderer wrote them.
        assert!(
            out.contains("- name: shop-db\n  kind: service\n  health: tcp\n  deployment: shop\n  profile: generic\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n  mem: 64MiB\n  cpu: 0.25\n  idle_timeout: 600s\n  cold_start_budget: 15s\n  health_path: /healthz\n"),
            "minimal apps expand to full form:\n{out}"
        );
        // And rendering is stable: a second pass changes nothing.
        let reparsed = parse(&out).expect("rendered output re-parses");
        assert_eq!(render(&reparsed), out, "render must be idempotent");
    }

    #[test]
    fn render_normalizes_scalars_through_their_parsed_forms() {
        let apps = parse(
            "apps:\n- name: alpha
  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  mem: 1GiB\n  idle_timeout: 10m\n",
        )
        .expect("parse");
        let out = render(&apps);
        assert!(
            out.contains("\n  mem: 1024MiB\n"),
            "GiB normalizes to MiB:\n{out}"
        );
        assert!(
            out.contains("\n  idle_timeout: 600s\n"),
            "minutes normalize to seconds:\n{out}"
        );
    }

    #[test]
    fn render_keeps_an_explicit_default() {
        // cpu is always a number downstream, so it always renders; an app that
        // never set one still reads back the same value.
        let apps = parse(
            "apps:\n- name: alpha
  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n",
        )
        .expect("parse");
        let out = render(&apps);
        assert!(out.contains("\n  cpu: 0.25\n"), "{out}");
        let reparsed = parse(&out).expect("round trip");
        assert_eq!(reparsed, apps);
    }

    #[test]
    fn upsert_replaces_by_name_and_remove_drops() {
        let mut apps = parse(
            "apps:\n- name: alpha
  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n- name: beta
  profile: go\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 8102\n",
        )
        .expect("parse");
        let replacement = apps[0].clone();
        upsert(&mut apps, replacement);
        assert_eq!(apps.len(), 2);
        assert!(remove(&mut apps, &Name::new("beta").unwrap()));
        assert_eq!(apps.len(), 1);
        assert!(!remove(&mut apps, &Name::new("beta").unwrap()));
    }
}
