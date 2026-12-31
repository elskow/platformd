use platform_domain::render::{remove, render, upsert};
use platform_domain::{parse, Name};

const SPEC: &str = "apps:\n- name: shop-web\n  links:\n  - shop-db\n  link_aliases:\n    shop-db: db\n  deployment: shop\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n- name: shop-db\n  kind: service\n  deployment: shop\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n- name: nightly\n  kind: job\n  image: ghcr.io/x/c@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n  mem: 256MiB\n  cpu: 1.0\n";

#[test]
fn render_omits_default_health_and_preserves_link_aliases() {
    let apps = parse(SPEC).expect("fixture parses");
    let out = render(&apps);
    let web = out
        .split("- name: shop-db")
        .next()
        .expect("shop-web renders first");
    assert_eq!(
        web,
        "apps:\n- name: shop-web\n  links:\n  - shop-db\n  link_aliases:\n    shop-db: db\n  deployment: shop\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n"
    );
    assert!(
        out.contains("- name: shop-db\n  kind: service\n  deployment: shop\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n  mem: 128MiB\n  cpu: 0.25\n  idle_timeout: 600s\n  cold_start_budget: 15s\n  health_path: /healthz\n"),
        "minimal apps expand with defaults and omit default health:\n{out}"
    );
    let reparsed = parse(&out).expect("rendered output re-parses");
    assert_eq!(render(&reparsed), out, "render must be idempotent");
}

#[test]
fn render_normalizes_scalars_through_their_parsed_forms() {
    let apps = parse(
        "apps:\n- name: alpha\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  mem: 1GiB\n  idle_timeout: 10m\n",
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
    let apps = parse(
        "apps:\n- name: alpha\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    )
    .expect("parse");
    let out = render(&apps);
    assert!(out.contains("\n  cpu: 0.25\n"), "{out}");
    assert!(out.contains("\n  mem: 128MiB\n"), "{out}");
    let reparsed = parse(&out).expect("round trip");
    assert_eq!(reparsed, apps);
}

#[test]
fn upsert_replaces_by_name_and_remove_drops() {
    let mut apps = parse(
        "apps:\n- name: alpha\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n- name: beta\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
    )
    .expect("parse");
    let replacement = apps[0].clone();
    upsert(&mut apps, replacement);
    assert_eq!(apps.len(), 2);
    assert!(remove(&mut apps, &Name::new("beta").unwrap()).is_some());
    assert_eq!(apps.len(), 1);
    assert!(remove(&mut apps, &Name::new("beta").unwrap()).is_none());
}

#[test]
fn render_emits_always_on_only_when_true() {
    let apps = parse(
        "apps:\n- name: alpha\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  always_on: true\n- name: beta\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
    )
    .expect("parse");
    let out = render(&apps);
    assert!(out.contains("  always_on: true\n"), "{out}");
    assert_eq!(out.matches("always_on").count(), 1, "{out}");
    let reparsed = parse(&out).expect("round trip");
    assert!(reparsed[0].always_on);
    assert!(!reparsed[1].always_on);
}
