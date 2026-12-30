use platform_domain::{parse, validate_with, Kind, Limits, Mem, Name, Port, Profile, Violation};
use std::fmt::Write as _;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn yaml(extra: &str) -> String {
    format!(
        "apps:\n  - name: go-hello\n    profile: go\n    image: ghcr.io/x/go-hello@sha256:{DIGEST}\n    port: 8101\n{extra}"
    )
}

fn load(raw: &str) -> Result<Vec<platform_domain::App>, platform_domain::LoadError> {
    Ok(validate_with(parse(raw)?, Limits::default())?)
}

#[test]
fn parses_minimal_spec_with_defaults() {
    let app = parse(&yaml("")).expect("valid").remove(0);
    assert_eq!(app.port.get(), 8101);
    assert_eq!(app.mem.mib_value(), 64);
    assert_eq!(app.cpu, 0.25);
    assert_eq!(app.idle_timeout.secs_value(), 600);
    assert_eq!(app.cold_start_budget.secs_value(), 15);
    assert_eq!(app.health_path, "/healthz");
    assert_eq!(app.port.container(), 9101);
}

#[test]
fn rejects_invalid_names() {
    for name in ["Go-hello", "go-hello-", "-go", "ab", "9go", "go_1"] {
        let doc = yaml("").replace("go-hello", name);
        assert!(parse(&doc).is_err(), "{name} should be rejected");
    }
    let long = format!("{}x", "a".repeat(32));
    assert!(parse(&yaml("").replace("go-hello", &long)).is_err());
}

#[test]
fn rejects_unpinned_images_and_out_of_range_ports() {
    assert!(parse(&yaml("").replace(DIGEST, "latest")).is_err());
    assert!(parse(&yaml("").replace("sha256:", "sha512:")).is_err());
    assert!(Port::new(8099).is_err());
    assert!(Port::new(8200).is_err());
    assert_eq!(Port::new(8101).unwrap().container(), 9101);
}

#[test]
fn budget_allows_overcommit_and_caps_single_apps() {
    let custom_limits = Limits {
        max_apps: std::num::NonZeroUsize::new(24).expect("non-zero"),
        budget_mib: 1024,
    };
    let app_spec = |count: usize, mem: &str| {
        let mut document = String::from("apps:\n");
        for index in 0..count {
            let _ = write!(
                document,
                "  - name: app-{index}\n    profile: generic\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: {}\n    mem: {mem}\n",
                8100 + index
            );
        }
        document
    };

    let three_sleeping = parse(&app_spec(3, "500MiB")).expect("valid yaml");
    let accepted = validate_with(three_sleeping, custom_limits)
        .expect("3x500MiB can be provisioned under a 1GiB active budget");
    assert_eq!(accepted.len(), 3);

    let too_big_single = parse(&app_spec(1, "1024MiB")).expect("valid yaml");
    let single_err = validate_with(too_big_single, custom_limits).unwrap_err();
    assert!(
        single_err.to_string().contains("memory budget"),
        "{single_err}"
    );

    let too_many_overcommitted = parse(&app_spec(7, "500MiB")).expect("valid yaml");
    let overcommit_err = validate_with(too_many_overcommitted, custom_limits).unwrap_err();
    assert!(
        overcommit_err.to_string().contains("memory budget"),
        "{overcommit_err}"
    );
    let _ = Kind::Web;
}

#[test]
fn rejects_duplicate_names_and_ports() {
    let same_name = format!(
        "{}{}",
        yaml(""),
        "  - name: go-hello\n    profile: go\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 8102\n"
    );
    let err = load(&same_name).unwrap_err();
    assert!(err.to_string().contains("duplicate name"), "{err}");

    let same_port = format!(
        "{}{}",
        yaml(""),
        "  - name: other-app\n    profile: go\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 8101\n"
    );
    let err = load(&same_port).unwrap_err();
    assert!(err.to_string().contains("duplicate port"), "{err}");
}

#[test]
fn allows_duplicate_native_service_ports() {
    let raw = format!(
        "apps:\n  - name: db-one\n    kind: service\n    health: tcp\n    profile: generic\n    image: ghcr.io/x/db@sha256:{DIGEST}\n    port: 5432\n    mem: 128MiB\n  - name: db-two\n    kind: service\n    health: tcp\n    profile: generic\n    image: ghcr.io/x/db@sha256:{DIGEST}\n    port: 5432\n    mem: 128MiB\n"
    );
    let apps = load(&raw).expect("services may share the same internal container port");
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].port.get(), 5432);
    assert_eq!(apps[1].port.get(), 5432);
}

#[test]
fn rejects_per_app_rule_violations() {
    for extra in [
        "    mem: 32MiB\n",
        "    cpu: 0\n",
        "    cpu: 5\n",
        "    idle_timeout: 30s\n",
        "    idle_timeout: 25h\n",
        "    cold_start_budget: 3s\n",
        "    cold_start_budget: 51s\n",
        "    health_path: healthz\n",
        "    env: { API_TOKEN: x }\n",
        "    volumes: [{ name: '', path: /data }]\n",
        "    volumes: [{ name: data, path: data }]\n",
        "    volumes: [{ name: data, path: /run/x }]\n",
        "    backup: { hour: 24, keep: 7 }\n",
        "    backup: { hour: 3, keep: 0 }\n",
    ] {
        let err = load(&yaml(extra)).unwrap_err();
        assert!(
            matches!(err, platform_domain::LoadError::Violation(_)),
            "{extra:?} should violate a rule, got {err}"
        );
    }
}

#[test]
fn rejects_unknown_keys_and_oversized_documents() {
    assert!(parse(&yaml("    nope: 1\n")).is_err());
    let mut huge = yaml("");
    huge.push_str(&"x".repeat(64 * 1024));
    assert!(parse(&huge).is_err());
}

#[test]
fn value_types_enforce_their_invariants() {
    assert!(Name::new("go-hello").is_ok());
    assert!(Name::new("Go").is_err());
    assert_eq!(Mem::parse("1GiB").unwrap().mib_value(), 1024);
    assert!(Mem::parse("64").is_err());
    assert_eq!(Profile::Jvm.mem_floor_mib(), 512);
    assert!(matches!(
        Violation::DuplicatePort(8101).to_string().as_str(),
        "duplicate port 8101 (V3)"
    ));
}

#[test]
fn a_link_cycle_is_rejected_before_it_reaches_systemd() {
    let doc = format!(
        "apps:\n  - name: shop-web\n    profile: generic\n    image: ghcr.io/x/a@sha256:{DIGEST}\n    port: 8101\n    mem: 256MiB\n    deployment: shop\n    links: [shop-db]\n  - name: shop-db\n    kind: service\n    health: tcp\n    profile: generic\n    image: ghcr.io/x/b@sha256:{DIGEST}\n    port: 5432\n    mem: 256MiB\n    deployment: shop\n    links: [shop-web]\n"
    );
    let error = load(&doc).expect_err("a cycle cannot be ordered");
    let message = error.to_string();
    assert!(
        message.contains("cycle"),
        "the message names the cycle: {message}"
    );
    assert!(
        message.contains("shop-web") && message.contains("shop-db"),
        "the message names every member of the cycle: {message}"
    );
}
