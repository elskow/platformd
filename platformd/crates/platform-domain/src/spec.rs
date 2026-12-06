use crate::app::App;
use crate::name::Name;
use crate::project::{
    validate_projects, validate_routes, FleetSpec, ProjectError, ProjectSource, QuotaDefaults,
    RouteSource,
};
use crate::validation::{check_document_size, Limits, Violation};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    apps: Vec<App>,
    #[serde(default)]
    projects: Vec<ProjectSource>,
    #[serde(default)]
    routes: Vec<RouteSource>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Readiness {
    Ready,
    MissingEnvFile { path: PathBuf, reason: String },
}

impl Readiness {
    pub fn is_ready(&self) -> bool {
        matches!(self, Readiness::Ready)
    }
}

#[derive(Debug)]
pub struct DesiredState {
    pub apps: Vec<CheckedApp>,
}

impl DesiredState {
    pub fn deployed(&self) -> impl Iterator<Item = &App> {
        self.apps
            .iter()
            .filter(|checked| checked.readiness.is_ready())
            .map(|checked| &checked.app)
    }

    pub fn configured_count(&self) -> usize {
        self.apps
            .iter()
            .filter(|checked| checked.readiness.is_ready())
            .count()
    }

    pub fn unconfigured(&self) -> impl Iterator<Item = &App> {
        self.apps
            .iter()
            .filter(|checked| !checked.readiness.is_ready())
            .map(|checked| &checked.app)
    }

    pub fn unconfigured_names(&self) -> impl Iterator<Item = &Name> {
        self.unconfigured().map(|app| &app.name)
    }
}

#[derive(Debug)]
pub struct CheckedApp {
    pub app: App,
    pub readiness: Readiness,
}

#[derive(Debug)]
pub enum ParseError {
    TooLarge,
    Yaml(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::TooLarge => write!(f, "spec exceeds 64 KiB"),
            ParseError::Yaml(message) => write!(f, "invalid apps.yaml: {message}"),
        }
    }
}

impl std::error::Error for ParseError {}

pub fn parse_fleet(raw: &str) -> Result<FleetSpec, ParseError> {
    check_document_size(raw).map_err(|_| ParseError::TooLarge)?;
    let document: Document =
        serde_yaml::from_str(raw).map_err(|e| ParseError::Yaml(e.to_string()))?;
    Ok(FleetSpec {
        apps: document.apps,
        projects: document.projects,
        routes: document.routes,
    })
}

pub fn parse(raw: &str) -> Result<Vec<App>, ParseError> {
    parse_fleet(raw).map(|fleet| fleet.apps)
}

pub fn validate_fleet(
    spec: &FleetSpec,
    limits: Limits,
    defaults: QuotaDefaults,
) -> Result<(), ProjectError> {
    validate_projects(&spec.projects, &spec.apps, limits, defaults)?;
    validate_routes(&spec.routes, &spec.apps, &spec.projects)
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Violation(#[from] Violation),
}
