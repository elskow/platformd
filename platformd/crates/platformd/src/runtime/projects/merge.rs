use super::cache::Cache;
use platform_domain::{
    reserve, validate_with, App, FleetSpec, Limits, Name, ProjectSource, QuotaDefaults, RouteSource,
    Violation,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Local,
    Project(String),
}

impl Origin {
    pub fn project_name(&self) -> Option<&str> {
        match self {
            Origin::Local => None,
            Origin::Project(name) => Some(name.as_str()),
        }
    }

    pub fn is_managed(&self) -> bool {
        !matches!(self, Origin::Local)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub project: Name,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct Fleet {
    pub apps: Vec<App>,
    pub origins: BTreeMap<Name, Origin>,
    pub revisions: BTreeMap<Name, String>,
    pub projects: Vec<ProjectSource>,
    pub routes: Vec<RouteSource>,
    pub stale: Vec<Stale>,
    pub errors: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    #[error(transparent)]
    Parse(#[from] platform_domain::ParseError),
    #[error(transparent)]
    Invalid(#[from] Violation),
    #[error("project {name}: {message}")]
    Project { name: String, message: String },
}

pub fn merge(
    spec: FleetSpec,
    cache: &Cache,
    limits: Limits,
    quota: QuotaDefaults,
) -> Result<Fleet, MergeError> {
    let reserved = reserve(&spec.projects, quota);
    let local_limits =
        platform_domain::local_limits(limits, reserved, spec.apps.len()).map_err(pool_error)?;
    validate_with(spec.apps.clone(), local_limits)?;

    let mut apps = spec.apps.clone();
    let mut origins: BTreeMap<Name, Origin> = spec
        .apps
        .iter()
        .map(|app| (app.name.clone(), Origin::Local))
        .collect();
    let mut revisions = BTreeMap::new();
    let mut names: BTreeSet<Name> = spec.apps.iter().map(|app| app.name.clone()).collect();
    let mut ports: BTreeSet<u16> = spec
        .apps
        .iter()
        .filter_map(|app| app.port.managed())
        .map(|port| port.get())
        .collect();
    let mut stale = Vec::new();
    let mut errors = Vec::new();

    for project in &spec.projects {
        let outcome = cache.apps(&project.name);
        let cached = match outcome {
            Ok(Some(cached)) => cached,
            Ok(None) => {
                let reason = format!("{}: not synced yet", project.name);
                errors.push(reason.clone());
                stale.push(Stale {
                    project: project.name.clone(),
                    reason,
                });
                continue;
            }
            Err(reason) => {
                let reason = format!("{}: {reason}", project.name);
                errors.push(reason.clone());
                stale.push(Stale {
                    project: project.name.clone(),
                    reason,
                });
                continue;
            }
        };
        if let Err(reason) = accept(project, &cached, quota, &names, &ports) {
            errors.push(reason.clone());
            stale.push(Stale {
                project: project.name.clone(),
                reason,
            });
            continue;
        }
        for app in &cached.apps {
            names.insert(app.name.clone());
            if let Some(port) = app.port.managed() {
                ports.insert(port.get());
            }
            origins.insert(app.name.clone(), Origin::Project(project.name.to_string()));
            revisions.insert(app.name.clone(), cached.commit.clone());
        }
        apps.extend(cached.apps.iter().cloned());
    }

    let routes = retain_known(spec.routes, &names, &mut errors);

    Ok(Fleet {
        apps,
        origins,
        revisions,
        projects: spec.projects,
        routes,
        stale,
        errors,
    })
}

pub fn local_only(
    spec: FleetSpec,
    limits: Limits,
    quota: QuotaDefaults,
) -> Result<Fleet, MergeError> {
    let reserved = reserve(&spec.projects, quota);
    let local_limits =
        platform_domain::local_limits(limits, reserved, spec.apps.len()).map_err(pool_error)?;
    validate_with(spec.apps.clone(), local_limits)?;
    let names: BTreeSet<Name> = spec.apps.iter().map(|app| app.name.clone()).collect();
    let mut errors = Vec::new();
    Ok(Fleet {
        origins: spec
            .apps
            .iter()
            .map(|app| (app.name.clone(), Origin::Local))
            .collect(),
        routes: retain_known(spec.routes, &names, &mut errors),
        apps: spec.apps,
        revisions: BTreeMap::new(),
        projects: Vec::new(),
        stale: Vec::new(),
        errors,
    })
}

fn accept(
    project: &ProjectSource,
    cached: &super::cache::CachedApps,
    quota: QuotaDefaults,
    names: &BTreeSet<Name>,
    ports: &BTreeSet<u16>,
) -> Result<(), String> {
    let own = project.quota(quota);
    let limits = Limits {
        max_apps: NonZeroUsize::new(own.apps).unwrap_or(NonZeroUsize::MIN),
        budget_mib: own.mib,
    };
    validate_with(cached.apps.clone(), limits)
        .map_err(|violation| format!("{}: {violation}", project.name))?;
    check_collisions(&project.name, &cached.apps, names, ports)
}

fn check_collisions(
    project: &Name,
    apps: &[App],
    names: &BTreeSet<Name>,
    ports: &BTreeSet<u16>,
) -> Result<(), String> {
    let mut seen_names = BTreeSet::new();
    let mut seen_ports = BTreeSet::new();
    for app in apps {
        if names.contains(&app.name) || !seen_names.insert(&app.name) {
            return Err(format!("{project}: {} is already in the fleet", app.name));
        }
        let Some(port) = app.port.managed() else {
            continue;
        };
        let raw = port.get();
        if ports.contains(&raw) || !seen_ports.insert(raw) {
            return Err(format!("{project}: port {raw} is already allocated"));
        }
    }
    Ok(())
}

fn pool_error(error: platform_domain::QuotaPoolError) -> MergeError {
    MergeError::Project {
        name: "projects".into(),
        message: error.to_string(),
    }
}

fn retain_known(
    routes: Vec<RouteSource>,
    names: &BTreeSet<Name>,
    errors: &mut Vec<String>,
) -> Vec<RouteSource> {
    let mut kept = Vec::new();
    let mut dropped = BTreeSet::new();
    for route in routes {
        if names.contains(&route.name) {
            kept.push(route);
        } else if dropped.insert(route.name.clone()) {
            errors.push(format!("{}: route names no app", route.name));
        }
    }
    kept
}
