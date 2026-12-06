#![allow(
    dead_code,
    reason = "one fixture module is shared by several test binaries"
)]

use platform_domain::{parse, render, render_fleet, App, Name, ProjectSource, RepoSlug};
use platformd::runtime::projects::{Cache, CachedProject};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

pub(crate) const PRIVATE_KEY: &str = "-----BEGIN RSA PRIVATE KEY-----
MIIEowIBAAKCAQEAzB0t01EoT9hxffL2QpT/+s/z6Ebclu1h8c3Xs6juhhNa5RJI
GDtujqVExmXW5g8GhxQc2eFP8fWdNfCdCxPpDejrfWvHeN6YqnAOxoth0rwAcHcD
qeW1v4f3tgzTqkR49d73htZBPcOpdM18hYE4Om5KSb0gs9g3guxnPf386lwNgaLv
blvD8LnV6eRKHkHcWjq+9tMlMFcvJL8hWBbXs0OX5R0RY6CclylvnTjViDdXSYFT
JbRNCIQhyokI7pCUKul+E+jz8it2ijzoHwrCVK/TDxj6Jb/NPWIblrsIvKoj1zte
ksc+0B9eRbjb4VP67JkaPYnYPsVSGAceMXkKVwIDAQABAoIBAA92PGTwFmop/rro
P0Be8h8pRpQ3Xflu5QcArVDWQK9WYwHMRzrSsbbLjTCsQUGvLLLp0p+sojY1gWG3
JuZSbUqY9NHM6tDcp9rtXykqINBqXmwmj9f8Zy6pmZmoUhZpVnJloAGOVGXd3wXS
lRa16bD/btA0K/iDrfzUdKOtDE4iZVmFeGu5HV/1DNi4B15rRHlda8Lu2Dc54VJC
cqSMtRZk/KsfgutgMaJd9sN+P0OvzXBUl1Btrk93r8aF+qIL0nBrjneGKPhmaeKD
rIB2u99/B/kdk4dHcX4SAQYcAA4t0nafBbxqMYy7lDKOhWluFhCdNUdMHMw+9I6b
THVtJ/UCgYEA7T8EUbjVEU11EtK7ejFWLoxFO33ewjMYqvVwka1Q5bRAXlbFlRgu
0wv2ek2offJOEaT7n0p6ZwryWejfNQobzMEaPHMJIFAzgIKAIpWNrQHBSFc4oRwq
tqSKN4daVMOT2nl35oyMi8qMUZ6mpJeo684sNVnCU8L2kfZMvO3dMQUCgYEA3D+w
ictqBaE1twKXScDMfKe6aYrRG5eg0yAUvB4BZNq7Y9Wl/iTd/45dhPNPvgZsz4yl
R4PSZJPihVMYgZ4LgepdOUVCtHvQzsQuyJKGvA0XJtpYg+V2NkIILXwAIxAeHgci
GZwpUscEoJ1W9Im2oss8MghLNmTfmNXN642F3KsCgYEA5k9nnQHmbY6ZGXXTo/Kj
LDrltrQhfLrntobgCbuLrgJG/o4T7wHz6tNRKjebWvDPktdroZ5GpyN8U4X6sV2n
0SSgmJBACstww89sHqa6S3pJrTVm9xgF6xpeRzuxmFnofY2vtPM6OTae81klguDr
jkauqfgB6xh4DwhgRIRRVxUCgYALckvsfWPfMweloT7XmGuINvdbMNm5Q2IaVtp9
BFoyMaP3hk0ALk5TT8TQegy05YSWLMsSMmmmzIDDSRRG+D3E3LdHmK/kzWKGvG9q
ASN7dnqzjDl5cV15aGkgZAdlyxqlmN1O02zaXnmBF2xDfTy+rS1NtFykUQ3F1abE
DTDdzQKBgBd3Jv2p0NesmKo/ziYKarFbXyxmkbnC0p31pBD50VXKvOYynv9anWZp
3dO5r7i03NulENL/ssLRuD8BGDbpAsfUKKsg3k2cwB6ciZKGSsJN+4zSOkfJglvl
sGdWefF4ODEfcz3Urvak40ggjlWFGOBzMc1HcAg3Zu8Bnzlkbg8E
-----END RSA PRIVATE KEY-----";

pub(crate) fn local_apps() -> Vec<App> {
    let raw = format!(
        "apps:\n  - name: go-hello\n    profile: generic\n    image: ghcr.io/acme/hello@sha256:{DIGEST}\n    port: 8100\n    mem: 128MiB\n"
    );
    parse(&raw).expect("fixture: local apps parse")
}

pub(crate) fn linked_apps() -> Vec<App> {
    let raw = format!(
        "apps:\n  - name: go-hello\n    profile: generic\n    image: ghcr.io/acme/hello@sha256:{DIGEST}\n    port: 8100\n    mem: 128MiB\n    links:\n      - prospectus-web\n"
    );
    parse(&raw).expect("fixture: linked apps parse")
}

pub(crate) fn project() -> ProjectSource {
    ProjectSource {
        name: Name::new("prospectus").expect("fixture: project name"),
        repo: RepoSlug::new("acme/prospectus").expect("fixture: repo"),
        branch: "main".into(),
        path: "deploy".into(),
        installation_id: Some(7),
        quota_mib: Some(256),
        quota_apps: Some(3),
    }
}

pub(crate) fn cached_apps(file: &Path) -> String {
    let raw = format!(
        "apps:\n  - name: prospectus-web\n    profile: generic\n    image: ghcr.io/acme/web@sha256:{DIGEST}\n    port: 8120\n    mem: 128MiB\n    deployment: prospectus\n    required_env:\n      - DATABASE_URL\n      - STRIPE_KEY\n"
    );
    let apps = parse(&raw).expect("fixture: cached apps parse");
    let yaml = render(&apps);
    let cache = Cache::new(file.join("projects"));
    cache
        .write(
            &Name::new("prospectus").expect("fixture: cache name"),
            &CachedProject {
                contract: serde_json::json!({ "version": 1, "apps": {} }),
                pinned_images: BTreeMap::new(),
                apps_yaml: yaml.clone(),
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
                nar_hash: None,
                evaluated_at: 1_700_000_000,
            },
        )
        .expect("fixture: cache write");
    yaml
}

pub(crate) fn write_spec(
    dir: &Path,
    apps: &[App],
    projects: &[ProjectSource],
    routes: &[platform_domain::RouteSource],
) -> String {
    let yaml = render_fleet(apps, projects, routes);
    std::fs::write(dir.join("apps.yaml"), &yaml).expect("fixture: spec write");
    yaml
}
