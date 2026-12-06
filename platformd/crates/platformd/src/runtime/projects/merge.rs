use super::cache::Cache;
use platform_domain::{
    reserve, validate_with, App, FleetSpec, Limits, Name, ProjectSource, Quota, QuotaDefaults,
    RouteSource, Violation,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Local,
    Project(String),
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
    let reserved = reservation(&spec.projects, quota)?;
    let local_limits = local_limits(limits, reserved, spec.apps.len())?;
    validate_with(spec.apps.clone(), local_limits)?;

    let mut apps = spec.apps.clone();
    let mut origins: BTreeMap<Name, Origin> = spec
        .apps
        .iter()
        .map(|app| (app.name.clone(), Origin::Local))
        .collect();
    let mut revisions = BTreeMap::new();
    let mut names: BTreeSet<Name> = spec.apps.iter().map(|app| app.name.clone()).collect();
    let mut ports: BTreeSet<u16> = spec.apps.iter().map(|app| app.port.get()).collect();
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
            ports.insert(app.port.get());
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
    let reserved = reservation(&spec.projects, quota)?;
    let local_limits = local_limits(limits, reserved, spec.apps.len())?;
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
    for app in &cached.apps {
        if names.contains(&app.name) {
            return Err(format!(
                "{}: {} is already in the fleet",
                project.name, app.name
            ));
        }
        if ports.contains(&app.port.get()) {
            return Err(format!(
                "{}: port {} is already allocated",
                project.name,
                app.port.get()
            ));
        }
    }
    Ok(())
}

fn reservation(projects: &[ProjectSource], quota: QuotaDefaults) -> Result<Quota, MergeError> {
    reserve(projects, quota).map_err(|error| MergeError::Project {
        name: "projects".into(),
        message: error.to_string(),
    })
}

fn local_limits(limits: Limits, reserved: Quota, local_apps: usize) -> Result<Limits, MergeError> {
    let slots = limits
        .max_apps
        .get()
        .checked_sub(reserved.apps)
        .ok_or_else(underflow)?;
    let budget_mib = limits
        .budget_mib
        .checked_sub(reserved.mib)
        .ok_or_else(underflow)?;
    if slots == 0 && local_apps > 0 {
        return Err(MergeError::Project {
            name: "projects".into(),
            message: "quotas leave no local app slots".into(),
        });
    }
    Ok(Limits {
        max_apps: NonZeroUsize::new(slots).unwrap_or(NonZeroUsize::MIN),
        budget_mib,
    })
}

fn underflow() -> MergeError {
    MergeError::Project {
        name: "projects".into(),
        message: "project quotas exceed the fleet budget".into(),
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
