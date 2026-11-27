use crate::app::App;
use crate::name::Name;
use crate::validation::{check_document_size, Violation};
use serde::Deserialize;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const ENV_FILE_MODE: u32 = 0o600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    apps: Vec<App>,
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
    pub fn routed(&self) -> impl Iterator<Item = &App> {
        self.apps
            .iter()
            .filter(|checked| checked.readiness.is_ready())
            .map(|checked| &checked.app)
    }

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

pub struct EnvFiles {
    root: PathBuf,
}

impl EnvFiles {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        EnvFiles { root: root.into() }
    }

    pub fn inspect(&self, app: &App) -> Readiness {
        let expected = app.env_file_name();
        match &app.env_file {
            None if !app.needs_env_file() => Readiness::Ready,
            None => Readiness::MissingEnvFile {
                path: self.root.join(&expected),
                reason: "env_file is not set".into(),
            },
            Some(declared) if *declared != expected => Readiness::MissingEnvFile {
                path: self.root.join(&expected),
                reason: format!("env_file must be {expected}"),
            },
            Some(_) => self.inspect_file(&self.root.join(expected)),
        }
    }

    fn inspect_file(&self, path: &Path) -> Readiness {
        let Ok(metadata) = std::fs::metadata(path) else {
            return Readiness::MissingEnvFile {
                path: path.to_path_buf(),
                reason: "env file is missing".into(),
            };
        };
        let mode = metadata.permissions().mode() & 0o777;
        if mode == ENV_FILE_MODE {
            Readiness::Ready
        } else {
            Readiness::MissingEnvFile {
                path: path.to_path_buf(),
                reason: format!("mode {mode:o}, want {ENV_FILE_MODE:o}"),
            }
        }
    }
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

pub fn parse(raw: &str) -> Result<Vec<App>, ParseError> {
    check_document_size(raw).map_err(|_| ParseError::TooLarge)?;
    let document: Document =
        serde_yaml::from_str(raw).map_err(|e| ParseError::Yaml(e.to_string()))?;
    Ok(document.apps)
}

pub fn load(raw: &str, env_files: &EnvFiles) -> Result<DesiredState, LoadError> {
    load_with(raw, env_files, crate::BUDGET_LIMIT_MIB)
}

pub fn load_with(
    raw: &str,
    env_files: &EnvFiles,
    budget_mib: u32,
) -> Result<DesiredState, LoadError> {
    let apps = crate::validation::validate_with(parse(raw)?, budget_mib)?;
    Ok(DesiredState {
        apps: apps
            .into_iter()
            .map(|app| {
                let readiness = env_files.inspect(&app);
                CheckedApp { app, readiness }
            })
            .collect(),
    })
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Violation(#[from] Violation),
}
