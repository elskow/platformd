use platform_domain::{App, CheckedApp, DesiredState, LoadError, Readiness};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const ENV_FILE_MODE: u32 = 0o600;

#[derive(Debug)]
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
            Some(_) => Self::inspect_file(&self.root.join(expected)),
        }
    }

    fn inspect_file(path: &Path) -> Readiness {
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

pub fn load_fleet(fleet: &super::projects::Fleet, env_root: &Path) -> DesiredState {
    let env_files = EnvFiles::at(env_root);
    DesiredState {
        apps: fleet
            .apps
            .iter()
            .map(|app| CheckedApp {
                readiness: env_files.inspect(app),
                app: app.clone(),
            })
            .collect(),
    }
}

pub fn load_with(
    raw: &str,
    env_root: &Path,
    limits: platform_domain::Limits,
) -> Result<DesiredState, LoadError> {
    let apps = platform_domain::validate_with(platform_domain::parse(raw)?, limits)?;
    let env_files = EnvFiles::at(env_root);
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
