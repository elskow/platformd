use platform_domain::render::{render_fleet, upsert};
use platform_domain::{
    local_limits, parse, parse_fleet, reserve, validate_fleet, Limits, Name, ProjectError, Quota,
    QuotaDefaults, QuotaPoolError, RepoSlug, MAX_PROJECTS,
};
use std::fmt::Write;

const FLEET: &str = "apps:
- name: shop-web
  image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
projects:
- name: prospectus
  repo: acme/prospectus
  branch: main
  path: deploy
  quota_mib: 128
  quota_apps: 3
  components:
    web:
      mem: 128MiB
      cpu: 0.5
routes:
- name: shop-web
  host: shop.helmyl.com
";

const APP: &str = "apps:
- name: shop-web
  image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
";

fn with_projects(projects: &str) -> String {
    format!("{APP}projects:\n{projects}")
}

fn validate(raw: &str) -> Result<(), ProjectError> {
    let spec = parse_fleet(raw).expect("the fixture parses");
    validate_fleet(&spec, Limits::default(), QuotaDefaults::default())
}

#[test]
fn a_fleet_round_trips_through_the_renderer() {
    let spec = parse_fleet(FLEET).expect("parses");
    let rendered = render_fleet(&spec.apps, &spec.projects, &spec.routes);
    let again = parse_fleet(&rendered).expect("rendered fleet parses");
    assert_eq!(again, spec);
}

#[test]
fn parse_returns_apps_and_parse_fleet_keeps_the_lists() {
    let spec = parse_fleet(FLEET).expect("parses");
    assert_eq!(spec.projects.len(), 1);
    assert_eq!(spec.routes.len(), 1);
    let apps = parse(FLEET).expect("parses");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name, Name::new("shop-web").expect("valid"));
}

#[test]
fn duplicate_project_names_are_rejected() {
    let raw = with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
- name: alpha
  repo: acme/beta
  branch: main
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::DuplicateName {
            name: "alpha".into()
        })
    );
}

#[test]
fn a_project_may_not_reuse_a_local_app_name() {
    let raw = with_projects(
        "- name: shop-web
  repo: acme/shop
  branch: main
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::NameCollision {
            name: "shop-web".into()
        })
    );
}

#[test]
fn a_project_may_not_reuse_a_local_deployment_name() {
    let raw = "apps:
- name: shop-db
  image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  port: 9001
  deployment: shop
projects:
- name: shop
  repo: acme/shop
  branch: main
";
    assert_eq!(
        validate(raw),
        Err(ProjectError::NameCollision {
            name: "shop".into()
        })
    );
}

#[test]
fn paths_must_be_relative_and_free_of_dot_dot() {
    for path in ["../deploy", "/deploy", "deploy/../secrets"] {
        let raw = with_projects(&format!(
            "- name: alpha
  repo: acme/alpha
  branch: main
  path: {path}
"
        ));
        assert_eq!(
            validate(&raw),
            Err(ProjectError::BadPath {
                name: "alpha".into()
            }),
            "{path}"
        );
    }
}

#[test]
fn repositories_must_be_owner_and_name() {
    for repo in ["acme", "acme/", "/name", "acme/na..me", "acme/name/extra"] {
        assert_eq!(
            RepoSlug::new(repo),
            Err(ProjectError::BadRepo(repo.into())),
            "{repo}"
        );
    }
    let raw = with_projects(
        "- name: alpha
  repo: acme
  branch: main
",
    );
    assert!(parse_fleet(&raw).is_err(), "the deserializer rejects it");
}

#[test]
fn the_same_source_cannot_be_connected_twice() {
    let raw = with_projects(
        "- name: alpha
  repo: acme/same
  branch: main
- name: beta
  repo: acme/same
  branch: main
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::DuplicateSource {
            repo: "acme/same".into(),
            branch: "main".into(),
            path: String::new(),
        })
    );
}

#[test]
fn too_many_projects_are_rejected_before_any_quota_math() {
    let mut projects = String::new();
    for index in 0..=MAX_PROJECTS {
        let _ = write!(
            projects,
            "- name: project-{index}
  repo: acme/repo-{index}
  branch: main
"
        );
    }
    assert_eq!(
        validate(&with_projects(&projects)),
        Err(ProjectError::TooManyProjects)
    );
}

#[test]
fn rendering_keeps_projects_and_routes_after_an_app_edit() {
    let mut spec = parse_fleet(FLEET).expect("parses");
    let mut edited = spec.apps[0].clone();
    edited.cpu = 0.75;
    upsert(&mut spec.apps, edited);
    let rendered = render_fleet(&spec.apps, &spec.projects, &spec.routes);
    let again = parse_fleet(&rendered).expect("parses");
    assert_eq!(again.projects, spec.projects);
    assert_eq!(again.routes, spec.routes);
    assert_eq!(again.apps, spec.apps);
}

#[test]
fn quotas_must_fit_the_global_budget() {
    let raw = with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
  quota_mib: 1024
- name: beta
  repo: acme/beta
  branch: main
  quota_mib: 1024
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::QuotaExceedsBudget {
            reserved_mib: 2048,
            budget_mib: 1536,
        })
    );

    let raw = with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
  quota_apps: 12
- name: beta
  repo: acme/beta
  branch: main
  quota_apps: 12
- name: gamma
  repo: acme/gamma
  branch: main
  quota_apps: 12
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::QuotaExceedsSlots {
            reserved_apps: 36,
            max_apps: 24,
        })
    );
}

#[test]
fn quota_ranges_are_enforced() {
    let raw = with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
  quota_mib: 8
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::BadQuotaMib {
            name: "alpha".into()
        })
    );
    let raw = with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
  quota_apps: 13
",
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::BadQuotaApps {
            name: "alpha".into()
        })
    );
}

#[test]
fn routes_must_name_a_known_app_or_project_component() {
    let raw = format!(
        "{APP}projects:
- name: prospectus
  repo: acme/prospectus
  branch: main
routes:
- name: other-web
"
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::UnknownRoute {
            name: "other-web".into()
        })
    );

    let raw = format!(
        "{APP}projects:
- name: prospectus
  repo: acme/prospectus
  branch: main
routes:
- name: prospectus-web
"
    );
    assert_eq!(validate(&raw), Ok(()));
}

#[test]
fn two_routes_cannot_share_a_host() {
    let raw = format!(
        "{APP}projects:
- name: prospectus
  repo: acme/prospectus
  branch: main
routes:
- name: shop-web
  host: shared.helmyl.com
- name: prospectus-web
  host: shared.helmyl.com
"
    );
    assert_eq!(
        validate(&raw),
        Err(ProjectError::DuplicateRoute {
            host: "shared.helmyl.com".into()
        })
    );
}

#[test]
fn a_route_without_a_host_round_trips() {
    let raw = format!("{APP}routes:\n- name: shop-web\n  host: null\n");
    let spec = parse_fleet(&raw).expect("parses");
    assert_eq!(spec.routes[0].host, None);
    let rendered = render_fleet(&spec.apps, &spec.projects, &spec.routes);
    let again = parse_fleet(&rendered).expect("parses");
    assert_eq!(again, spec);
}

#[test]
fn reserve_sums_explicit_quotas_over_the_defaults() {
    let spec = parse_fleet(&with_projects(
        "- name: alpha
  repo: acme/alpha
  branch: main
  quota_mib: 128
  quota_apps: 3
- name: beta
  repo: acme/beta
  branch: main
",
    ))
    .expect("parses");
    assert_eq!(
        reserve(&spec.projects, QuotaDefaults::default()),
        Quota { mib: 384, apps: 7 }
    );
    let defaults = QuotaDefaults::default();
    assert_eq!((defaults.mib, defaults.apps), (256, 4));
}

#[test]
fn the_local_pool_subtracts_the_reservation() {
    let limits = Limits {
        max_apps: std::num::NonZeroUsize::new(24).expect("slots"),
        budget_mib: 1536,
        enforce_limits: true,
    };
    let pool = local_limits(limits, Quota { mib: 512, apps: 6 }, 3).expect("pool");
    assert_eq!(pool.max_apps.get(), 18);
    assert_eq!(pool.budget_mib, 1024);
}

#[test]
fn the_local_pool_rejects_an_overdrawn_reservation() {
    let limits = Limits {
        max_apps: std::num::NonZeroUsize::new(4).expect("slots"),
        budget_mib: 512,
        enforce_limits: true,
    };
    assert_eq!(
        local_limits(limits, Quota { mib: 600, apps: 1 }, 0),
        Err(QuotaPoolError::Budget)
    );
}

#[test]
fn the_local_pool_requires_a_slot_for_each_local_app() {
    let limits = Limits {
        max_apps: std::num::NonZeroUsize::new(4).expect("slots"),
        budget_mib: 512,
        enforce_limits: true,
    };
    assert_eq!(
        local_limits(limits, Quota { mib: 128, apps: 4 }, 1),
        Err(QuotaPoolError::Slots)
    );
    assert_eq!(
        local_limits(limits, Quota { mib: 128, apps: 4 }, 0)
            .expect("an empty local fleet needs no slot")
            .max_apps
            .get(),
        1
    );
}

#[test]
fn uncapped_limits_skip_quota_pool_and_project_budget_checks() {
    let limits = Limits {
        max_apps: std::num::NonZeroUsize::new(1).expect("slots"),
        budget_mib: 64,
        enforce_limits: false,
    };
    assert_eq!(
        local_limits(
            limits,
            Quota {
                mib: 1024,
                apps: 10
            },
            5
        )
        .expect("uncapped pool"),
        limits
    );
    let spec = parse_fleet(
        "apps: []\nprojects:\n  - name: demo\n    repo: acme/demo\n    branch: main\n    quota_mib: 512\n    quota_apps: 8\n",
    )
    .expect("parse fleet");
    assert!(validate_fleet(&spec, limits, QuotaDefaults::default()).is_ok());
}
