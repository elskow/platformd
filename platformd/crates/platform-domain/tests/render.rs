use platform_domain::render::{remove, render, upsert};
use platform_domain::{parse, Name};

const SPEC: &str = "apps:\n- name: shop-web\n  links:\n  - shop-db\n  deployment: shop\n  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n- name: shop-db\n  kind: service\n  health: tcp\n  deployment: shop\n  profile: generic\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n- name: nightly\n  kind: job\n  health: none\n  profile: python\n  image: ghcr.io/x/c@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n  port: 9000\n  mem: 256MiB\n  cpu: 1.0\n";

#[test]
fn render_matches_the_historical_bytes() {
    let apps = parse(SPEC).expect("fixture parses");
    let out = render(&apps);
    let web = out
        .split("- name: shop-db")
        .next()
        .expect("shop-web renders first");
    assert_eq!(
        web,
        "apps:\n- name: shop-web\n  links:\n  - shop-db\n  deployment: shop\n  profile: go\n  image: ghcr.io/x/alpha@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  port: 8101\n  mem: 128MiB\n  cpu: 0.5\n  idle_timeout: 600s\n  cold_start_budget: 20s\n  health_path: /healthz\n  env_file: shop-web.env\n  env:\n    DIRECT: '1'\n  volumes:\n  - name: data\n    path: /var/lib/data\n  backup:\n    hour: 3\n    keep: 7\n"
    );
    assert!(
        out.contains("- name: shop-db\n  kind: service\n  health: tcp\n  deployment: shop\n  profile: generic\n  image: ghcr.io/x/beta@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  port: 5432\n  mem: 64MiB\n  cpu: 0.25\n  idle_timeout: 600s\n  cold_start_budget: 15s\n  health_path: /healthz\n"),
        "minimal apps expand to full form:\n{out}"
    );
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
