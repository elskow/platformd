use crate::app::App;
use crate::host::Host;
use crate::name::Name;
use crate::validation::Limits;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;
use std::fmt;

pub const MAX_PROJECTS: usize = 8;

const MAX_REPO_PART_BYTES: usize = 100;
const MAX_BRANCH_BYTES: usize = 100;
const MAX_PATH_BYTES: usize = 200;
const MIN_QUOTA_MIB: u32 = 32;
const MAX_QUOTA_MIB: u32 = 1024;
const MIN_QUOTA_APPS: usize = 1;
const MAX_QUOTA_APPS: usize = 12;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProjectSource {
    pub name: Name,
    pub repo: RepoSlug,
    pub branch: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_mib: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_apps: Option<usize>,
}

impl ProjectSource {
    pub fn quota(&self, defaults: QuotaDefaults) -> Quota {
        Quota {
            mib: self.quota_mib.unwrap_or(defaults.mib),
            apps: self.quota_apps.unwrap_or(defaults.apps),
        }
    }

    pub fn validate(&self) -> Result<(), ProjectError> {
        if !is_valid_repo(self.repo.as_str()) {
            return Err(ProjectError::BadRepo(self.repo.to_string()));
        }
        if !is_valid_branch(&self.branch) {
            return Err(ProjectError::BadBranch {
                name: self.name.to_string(),
            });
        }
        if !is_valid_path(&self.path) {
            return Err(ProjectError::BadPath {
                name: self.name.to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RouteSource {
    pub name: Name,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Host>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct RepoSlug(String);

impl RepoSlug {
    pub fn new(raw: impl Into<String>) -> Result<Self, ProjectError> {
        let raw = raw.into();
        if is_valid_repo(&raw) {
            Ok(RepoSlug(raw))
        } else {
            Err(ProjectError::BadRepo(raw))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RepoSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for RepoSlug {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        RepoSlug::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FleetSpec {
    pub apps: Vec<App>,
    pub projects: Vec<ProjectSource>,
    pub routes: Vec<RouteSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    pub mib: u32,
    pub apps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuotaDefaults {
    pub mib: u32,
    pub apps: usize,
}

impl Default for QuotaDefaults {
    fn default() -> Self {
        QuotaDefaults { mib: 256, apps: 4 }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProjectError {
    #[error("the repository must be owner/name: {0:?}")]
    BadRepo(String),
    #[error("{name}: branch must be 1-100 bytes without spaces or leading '-'")]
    BadBranch { name: String },
    #[error("{name}: path must be relative and must not contain '..'")]
    BadPath { name: String },
    #[error("{name} is already a project")]
    DuplicateName { name: String },
    #[error("{name} collides with a local app or deployment")]
    NameCollision { name: String },
    #[error("{repo} {branch} {path} is connected twice")]
    DuplicateSource {
        repo: String,
        branch: String,
        path: String,
    },
    #[error("more than {MAX_PROJECTS} projects")]
    TooManyProjects,
    #[error("project quotas reserve {reserved_mib} MiB of a {budget_mib} MiB budget")]
    QuotaExceedsBudget { reserved_mib: u32, budget_mib: u32 },
    #[error("project quotas reserve {reserved_apps} of {max_apps} app slots")]
    QuotaExceedsSlots {
        reserved_apps: usize,
        max_apps: usize,
    },
    #[error("{name}: quota_mib must be 32-1024")]
    BadQuotaMib { name: String },
    #[error("{name}: quota_apps must be 1-12")]
    BadQuotaApps { name: String },
    #[error("{name} is routed but is not a known app")]
    UnknownRoute { name: String },
    #[error("{host} is assigned to two apps")]
    DuplicateRoute { host: String },
    #[error("{name} already has a route entry")]
    DuplicateRouteApp { name: String },
    #[error("{name} is not a web app and cannot have a public route")]
    NonWebRoute { name: String },
    #[error("{name} overlaps route namespace with {other}")]
    PrefixCollision { name: String, other: String },
}

pub fn reserve(projects: &[ProjectSource], defaults: QuotaDefaults) -> Quota {
    let mut quota = Quota { mib: 0, apps: 0 };
    for project in projects {
        let reserved = project.quota(defaults);
        quota.mib = quota.mib.saturating_add(reserved.mib);
        quota.apps = quota.apps.saturating_add(reserved.apps);
    }
    quota
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum QuotaPoolError {
    #[error("project quotas exceed the fleet budget")]
    Budget,
    #[error("project quotas leave no local app slots")]
    Slots,
}

pub fn local_limits(
    limits: Limits,
    reserved: Quota,
    local_apps: usize,
) -> Result<Limits, QuotaPoolError> {
    let slots = limits
        .max_apps
        .get()
        .checked_sub(reserved.apps)
        .ok_or(QuotaPoolError::Slots)?;
    let budget_mib = limits
        .budget_mib
        .checked_sub(reserved.mib)
        .ok_or(QuotaPoolError::Budget)?;
    if slots == 0 && local_apps > 0 {
        return Err(QuotaPoolError::Slots);
    }
    Ok(Limits {
        max_apps: std::num::NonZeroUsize::new(slots.max(1)).expect("clamped to at least one"),
        budget_mib,
    })
}

pub fn validate_projects(
    projects: &[ProjectSource],
    apps: &[App],
    limits: Limits,
    defaults: QuotaDefaults,
) -> Result<(), ProjectError> {
    if projects.len() > MAX_PROJECTS {
        return Err(ProjectError::TooManyProjects);
    }
    for project in projects {
        project.validate()?;
        let effective = project.quota(defaults);
        if !(MIN_QUOTA_MIB..=MAX_QUOTA_MIB).contains(&effective.mib) {
            return Err(ProjectError::BadQuotaMib {
                name: project.name.to_string(),
            });
        }
        if !(MIN_QUOTA_APPS..=MAX_QUOTA_APPS).contains(&effective.apps) {
            return Err(ProjectError::BadQuotaApps {
                name: project.name.to_string(),
            });
        }
    }

    let reserved = reserve(projects, defaults);
    if reserved.mib > limits.budget_mib {
        return Err(ProjectError::QuotaExceedsBudget {
            reserved_mib: reserved.mib,
            budget_mib: limits.budget_mib,
        });
    }
    if reserved.apps > limits.max_apps.get() {
        return Err(ProjectError::QuotaExceedsSlots {
            reserved_apps: reserved.apps,
            max_apps: limits.max_apps.get(),
        });
    }

    let mut names: BTreeSet<&str> = BTreeSet::new();
    for project in projects {
        if !names.insert(project.name.as_str()) {
            return Err(ProjectError::DuplicateName {
                name: project.name.to_string(),
            });
        }
        let prefix = format!("{}-", project.name);
        if apps
            .iter()
            .any(|app| app.name == project.name || app.deployment.as_ref() == Some(&project.name))
        {
            return Err(ProjectError::NameCollision {
                name: project.name.to_string(),
            });
        }
        if let Some(other) = projects
            .iter()
            .find(|other| other.name != project.name && other.name.as_str().starts_with(&prefix))
        {
            return Err(ProjectError::PrefixCollision {
                name: project.name.to_string(),
                other: other.name.to_string(),
            });
        }
        if let Some(app) = apps
            .iter()
            .find(|app| app.name.as_str().starts_with(&prefix))
        {
            return Err(ProjectError::PrefixCollision {
                name: project.name.to_string(),
                other: app.name.to_string(),
            });
        }
    }

    let mut sources: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
    for project in projects {
        if !sources.insert((
            project.repo.as_str(),
            project.branch.as_str(),
            project.path.as_str(),
        )) {
            return Err(ProjectError::DuplicateSource {
                repo: project.repo.to_string(),
                branch: project.branch.clone(),
                path: project.path.clone(),
            });
        }
    }

    Ok(())
}

pub fn validate_routes(
    routes: &[RouteSource],
    apps: &[App],
    projects: &[ProjectSource],
) -> Result<(), ProjectError> {
    let mut hosts: BTreeSet<&Host> = BTreeSet::new();
    for route in routes {
        if let Some(host) = &route.host {
            if !hosts.insert(host) {
                return Err(ProjectError::DuplicateRoute {
                    host: host.to_string(),
                });
            }
        }
    }

    let mut names: BTreeSet<&str> = BTreeSet::new();
    for route in routes {
        if !names.insert(route.name.as_str()) {
            return Err(ProjectError::DuplicateRouteApp {
                name: route.name.to_string(),
            });
        }
    }

    for route in routes {
        let local = apps.iter().find(|app| app.name == route.name);
        if let Some(app) = local {
            if !app.exposes_route() {
                return Err(ProjectError::NonWebRoute {
                    name: route.name.to_string(),
                });
            }
            continue;
        }
        let component = projects.iter().any(|project| {
            route
                .name
                .as_str()
                .strip_prefix(project.name.as_str())
                .is_some_and(|rest| rest.starts_with('-'))
        });
        if !component {
            return Err(ProjectError::UnknownRoute {
                name: route.name.to_string(),
            });
        }
    }

    Ok(())
}

fn is_valid_repo(raw: &str) -> bool {
    let mut parts = raw.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    is_valid_repo_part(owner) && is_valid_repo_part(name)
}

fn is_valid_repo_part(part: &str) -> bool {
    (1..=MAX_REPO_PART_BYTES).contains(&part.len())
        && !part.starts_with('.')
        && !part.starts_with('-')
        && !part.contains("..")
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_valid_branch(branch: &str) -> bool {
    (1..=MAX_BRANCH_BYTES).contains(&branch.len())
        && !branch.starts_with('-')
        && !branch
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte == b' ')
}

fn is_valid_path(path: &str) -> bool {
    if path.is_empty() {
        return true;
    }
    path.len() <= MAX_PATH_BYTES
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        })
}
