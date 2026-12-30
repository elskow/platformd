use serde_json::json;
use std::path::{Path, PathBuf};

pub(crate) const OLD_SHA: &str = "1111111111111111111111111111111111111111";
pub(crate) const CONTRACT: &str = r#"{"version":1,"apps":{"web":{"profile":"go","build":{"output":"packages.{system}.image"},"links":["db"],"health_path":"/healthz","env":["DATABASE_URL"]},"db":{"kind":"service","health":"tcp","profile":"generic","mem":"128MiB","image":"docker.io/library/postgres:16@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","port":5442}}}"#;
pub(crate) const METADATA: &str = r#"{"locked":{"rev":"2222222222222222222222222222222222222222","narHash":"sha256-devnar"}}"#;
const IMAGE_HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

pub(crate) const APPS_YAML: &str = r"apps:
- name: shop-web
  kind: web
  profile: go
  image: example.com/shop/web:1@sha256:abababababababababababababababababababababababababababababababab
  port: 8100
  mem: 64MiB
  deployment: store
  health_path: /healthz
- name: shop-db
  kind: service
  health: tcp
  profile: generic
  image: example.com/shop/db:1@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd
  port: 5432
  mem: 128MiB
  deployment: store
  backup:
    hour: 3
    keep: 7
  volumes:
  - name: pgdata
    path: /var/lib/postgresql/data
- name: billing
  kind: web
  profile: go
  image: example.com/shop/billing:1@sha256:efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef
  port: 8101
  mem: 64MiB
  deployment: ops
  health_path: /healthz
- name: nightly
  kind: job
  health: none
  profile: generic
  image: example.com/shop/nightly:1@sha256:abababababababababababababababababababababababababababababababab
  port: 9002
  mem: 128MiB
  deployment: ops
- name: cache
  kind: service
  health: tcp
  profile: generic
  image: example.com/shop/cache:1@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd
  port: 6379
  mem: 128MiB
projects:
- name: prospectus
  repo: acme/prospectus
  branch: main
  path: deploy
  quota_mib: 256
  quota_apps: 4
- name: atlas
  repo: acme/atlas
  branch: main
  quota_mib: 128
  quota_apps: 3
- name: orbit
  repo: acme/orbit
  branch: main
  quota_mib: 128
  quota_apps: 3
- name: horizon
  repo: acme/horizon
  branch: main
  quota_mib: 128
  quota_apps: 3
routes:
- name: shop-web
- name: prospectus-web
";

const PROSPECTUS_APPS: &str = r"apps:
- name: prospectus-web
  kind: web
  health: http
  profile: go
  image: ghcr.io/acme/prospectus-web@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  port: 8110
  mem: 64MiB
  deployment: prospectus
  health_path: /healthz
  links:
  - prospectus-db
  env_file: prospectus-web.env
  required_env:
  - DATABASE_URL
  - STRIPE_KEY
- name: prospectus-db
  kind: service
  health: tcp
  profile: generic
  image: docker.io/library/postgres:16@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
  port: 5442
  mem: 128MiB
  deployment: prospectus
  volumes:
  - name: pgdata
    path: /var/lib/postgresql/data
";
const ATLAS_APPS: &str = r"apps:
- name: atlas-web
  kind: web
  health: http
  profile: go
  image: ghcr.io/acme/atlas-web@sha256:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
  port: 8111
  mem: 64MiB
  deployment: atlas
  health_path: /healthz
  env_file: atlas-web.env
  required_env:
  - DATABASE_URL
";

pub(crate) const DEV_KEY: &str = r"-----BEGIN RSA PRIVATE KEY-----
MIIEpAIBAAKCAQEAxR0r0xjEftTqEeQjTV5nX6oSxpq4uNC64f9CdJ5yG68dNVTx
p0YOCk0skAKryOXgAok1BsewG8hfCw6FRAwl+TKmCGxxoEt7uOhJunZoN+rVZtDj
YxIlooNMd4rrrOEooEq1URXGTCMLKv34lDs62VOlTIl/BEbd/qxcpii1hR1cAesp
/olClg9khqRDJYAiBK9BB7giAk/SRoCCqsoAs9kNg69BWSfwrTDJ1OqBUL8V8P+K
CGQf6qvYXM1xxH7y1ZCuvlKoPCOR96CdHbW7rsCWsg5Wx8HY+OD0ig6KT1ZGuGdV
2+4MOtB1/V0Y/GFbhZuGkfDt8PA4sUQSUXaJWQIDAQABAoIBACePWDlQsjcGQkf+
8nrXpIWVm5kSelpVQfyTf2HqXtphhcorVyiMLcsxe+0XLCTwxcmcgfDvaM/aogCV
FHf4vDJMUPhF03QpUhZlQE7U7suyLMwqxkge30DDezhOwEf9FGs/My6n4RlsuxQQ
zq/pR0FQwU8gFUbldi5jp2CNsQia5q124ox12B/mmsaGP0zmKuJGImtdwalz4M4v
oCvvPBh1GrllassA2xa26zQj2LTf8mcF9tL9f6aJxurQl7ZgZYBz2uVGol/2KSHH
BfIvzWLrJMhJZAuwbfS4agg68u8VBN/eEMix8uYoRpXmc7Dq57IDGe23lwb9S28P
MecT6mUCgYEA4ocRy3NFWOc7zARtr6NlKTGH8Y8pX1cT9B2euPtHtqNhnbSTFl9r
KtCccNYYaGBDs1860w6Q8esCf4Buqph8vBQkW+P2cZ8UsORE2L+ZX/EYy7RYWFM6
05Gh4wSsKLGSRVhzr/NBS3NIoZHcdHJHSZRj2sANN+vbEPmbR8ho7vMCgYEA3sJs
h9aZjyUXKLCX+UJaqPBoDRduwybBrC1FtISkmjhNzSUdhtB7btmQAkkXaLSFwOiH
RbNhlGndNTFRPaUvRg59maheSIISV4K5XwS4lCGbu0ad6VYE74sNMGCPaoKnfhjz
ddHjeNxVWN0ly9kXbj0R1fYZufqk4gg5lDVJcYMCgYBrR2ZRAKU95jx2cT506J/W
82MbLh58zWNgv8pUdoRO5W8sXcEu3j+FhkggU/Q5MiW9xAK6w3I3b4G+WleOqSqh
c7SIZBxpUNper6w/LfX37tk8V4tjQP9iBN0zAxp5JydLeglHsZ8hmVYzVj2eVCSY
nxLvHPblneggUOWOCEZRqwKBgQCfCeR+nyKHZo3ASURXe55Km0lOf3pe7h68FJ59
oW37hVNWsbcA93wIyl/cod6KrMgJ0Hozszxpv6NlRM6h2nuD4vidae3WircZr4U1
Z6N4bv5GmMZJP1bKx1YlQetiueFnT90SM0XalkSA63L+tQHbfNJtFgWMGHz7u6+Q
NvM2jQKBgQCVkeTmPyqte/zin7KAb7xk8uKpe31uszQXi7+x9VZyhSd0N9BiBJmz
GjKPE70QcBMQxIlc32/o7dgyni0ky+rF+YXu0kIgtftaN/u0ja5zAcKHyCFuPnKB
oYEjuKMrC5U6+KhLSnXZl3aIxUiJaYEtoQ/MtOUeO3lW6zK67bMFSQ==
-----END RSA PRIVATE KEY-----";

pub(crate) struct Seeded {
    pub(crate) nix_bin: PathBuf,
    pub(crate) podman_bin: PathBuf,
}

#[expect(
    clippy::too_many_lines,
    reason = "one linear seed sequence for devserve fixtures"
)]
pub(crate) fn seed(home: &Path) -> Seeded {
    let now = platformd::unix_now();
    let cache = home.join("projects");
    std::fs::create_dir_all(&cache).expect("projects cache");

    write(
        &cache,
        "prospectus.json",
        cache_json(PROSPECTUS_APPS, OLD_SHA, now),
    );
    write(
        &cache,
        "prospectus.status.json",
        status_json(OLD_SHA, None, now),
    );
    write(
        &cache,
        "atlas.json",
        cache_json(ATLAS_APPS, "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b", now),
    );
    write(
        &cache,
        "atlas.status.json",
        status_json(
            "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b",
            Some("registry: unauthorized pulling ghcr.io/acme/atlas-web"),
            now,
        ),
    );
    write(
        &cache,
        "orbit.json",
        cache_json(
            "apps:\n- name: [",
            "3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c",
            now,
        ),
    );
    write(
        &cache,
        "orbit.status.json",
        status_json("3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c", None, now),
    );


    let settings = home.join(".config/platformd");
    std::fs::create_dir_all(&settings).expect("github settings dir");
    std::fs::write(
        settings.join("github.json"),
        json!({
            "app_id": 1_234_567,
            "slug": "platformd-dev",
            "private_key_pem": DEV_KEY,
            "installation_id": 424_242,
            "webhook_secret": "dev-webhook-secret",
        })
        .to_string(),
    )
    .expect("github settings");

    let store_dir = home.join("nix-store");
    std::fs::create_dir_all(&store_dir).expect("nix store dir");
    let archive = store_dir.join("prospectus-web.tar");

    let nix = home.join("fake-nix.sh");
    let nix_script = format!(
        "#!/bin/sh\n\
printf '%s\\n' \"$*\" >> '{home}/nix.log'\n\
case \"$1\" in\n\
  flake) printf '%s' '{METADATA}' ;;\n\
  eval) printf '%s' '{CONTRACT}' ;;\n\
  build)\n\
    out=''\n\
    prev=''\n\
    for arg in \"$@\"; do\n\
      if [ \"$prev\" = '--out-link' ]; then out=\"$arg\"; fi\n\
      prev=\"$arg\"\n\
    done\n\
    printf 'evaluating flake...\\n' >&2\n\
    sleep 0.25\n\
    printf 'building /nix/store/demo-web-image.drv\\n' >&2\n\
    sleep 0.25\n\
    printf 'copying path to image archive\\n' >&2\n\
    sleep 0.25\n\
    printf 'fake-tarball' > '{archive}'\n\
    if [ -n \"$out\" ]; then ln -sf '{archive}' \"$out\"; fi\n\
    printf '%s\\n' '{archive}'\n\
    ;;\n\
  store) exit 0 ;;\n\
  *) exit 1 ;;\n\
esac\n",
        home = home.display(),
        archive = archive.display(),
    );
    std::fs::write(&nix, nix_script).expect("fake nix");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).expect("nix mode");
    }

    let podman = home.join("fake-podman.sh");
    let podman_script = format!(
        "#!/bin/sh\n\
printf '%s\\n' \"$*\" >> '{home}/podman.log'\n\
case \"$1\" in\n\
  load) printf 'Loaded image: localhost/platformd/prospectus-web:built\\n' ;;\n\
  image)\n\
    if [ \"$2\" = 'inspect' ]; then printf '%s\\n' '{IMAGE_HEX}'; else exit 1; fi\n\
    ;;\n\
  tag|untag) exit 0 ;;\n\
  *) exit 0 ;;\n\
esac\n",
        home = home.display(),
    );
    std::fs::write(&podman, podman_script).expect("fake podman");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&podman, std::fs::Permissions::from_mode(0o755))
            .expect("podman mode");
    }

    Seeded {
        nix_bin: nix,
        podman_bin: podman,
    }
}

fn write(root: &Path, name: &str, body: String) {
    std::fs::write(root.join(name), body).expect("project fixture");
}

fn cache_json(apps_yaml: &str, commit: &str, now: u64) -> String {
    json!({
        "contract": serde_json::from_str::<serde_json::Value>(CONTRACT).expect("contract fixture"),
        "pinned_images": {},
        "apps_yaml": apps_yaml,
        "commit": commit,
        "nar_hash": "sha256-devnar",
        "evaluated_at": now,
    })
    .to_string()
}

fn status_json(commit: &str, error: Option<&str>, now: u64) -> String {
    json!({
        "last_attempt": now,
        "last_error": error,
        "commit": commit,
        "evaluated_at": now,
    })
    .to_string()
}
