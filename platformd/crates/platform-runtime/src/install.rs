use crate::units::render;
use platform_core::{App, Name};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct UnitPaths {
    pub socket: PathBuf,
    pub bridge: PathBuf,
    pub container: PathBuf,
}

impl UnitPaths {
    pub fn all(&self) -> [&PathBuf; 3] {
        [&self.socket, &self.bridge, &self.container]
    }
}

#[derive(Debug, Clone)]
pub struct InstallDirs {
    pub containers: PathBuf,
    pub user_units: PathBuf,
    pub lastgood: PathBuf,
}

impl InstallDirs {
    pub fn under_home(home: &Path) -> Self {
        InstallDirs {
            containers: home.join(".config/containers/systemd"),
            user_units: home.join(".config/systemd/user"),
            lastgood: home.join(".local/state/platformd/lastgood"),
        }
    }

    pub fn paths_for(&self, name: &Name) -> UnitPaths {
        UnitPaths {
            socket: self.user_units.join(format!("app-{name}.socket")),
            bridge: self.user_units.join(format!("app-{name}-bridge.service")),
            container: self.containers.join(format!("app-{name}.container")),
        }
    }

    pub fn network_unit_path(&self) -> PathBuf {
        self.containers
            .join(format!("{}.network", crate::units::NETWORK))
    }

    pub fn deployment_target_path(&self, deployment: &str) -> PathBuf {
        self.user_units
            .join(format!("deployment-{deployment}.target"))
    }

    pub fn lastgood_dir(&self, name: &Name) -> PathBuf {
        self.lastgood.join(name.as_str())
    }
}

pub fn install_deployment(
    dirs: &InstallDirs,
    commit: &str,
    deployment: &str,
    members: &[&App],
) -> Result<PathBuf, InstallError> {
    let path = dirs.deployment_target_path(deployment);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    write_file(
        &path,
        &crate::units::deployment_target(commit, deployment, members),
    )?;
    Ok(path)
}

pub fn remove_deployment(dirs: &InstallDirs, deployment: &str) -> Result<(), InstallError> {
    let path = dirs.deployment_target_path(deployment);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(InstallError::Io { path, source }),
    }
}

pub fn install_network(dirs: &InstallDirs, commit: &str) -> Result<PathBuf, InstallError> {
    let path = dirs.network_unit_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    write_file(&path, &crate::units::network_unit(commit))?;
    Ok(path)
}

pub fn install(app: &App, dirs: &InstallDirs, commit: &str) -> Result<UnitPaths, InstallError> {
    let units = render(app, commit);
    let paths = dirs.paths_for(&app.name);

    for dir in [&dirs.containers, &dirs.user_units, &dirs.lastgood] {
        std::fs::create_dir_all(dir).map_err(|source| InstallError::Io {
            path: dir.clone(),
            source,
        })?;
    }

    let mut writes: Vec<(std::path::PathBuf, String)> = Vec::with_capacity(3);
    if let Some(socket) = &units.socket {
        writes.push((paths.socket.clone(), socket.clone()));
    }
    if let Some(bridge) = &units.bridge {
        writes.push((paths.bridge.clone(), bridge.clone()));
    }
    writes.push((paths.container.clone(), units.container.clone()));
    for (path, content) in &writes {
        write_file(path, content)?;
    }

    let lastgood = dirs.lastgood_dir(&app.name);
    std::fs::create_dir_all(&lastgood).map_err(|source| InstallError::Io {
        path: lastgood.clone(),
        source,
    })?;
    for (path, content) in &writes {
        let target = lastgood.join(path.file_name().unwrap_or_default());
        write_file(&target, content)?;
    }

    Ok(paths)
}

pub fn uninstall(name: &Name, dirs: &InstallDirs) -> Result<Vec<PathBuf>, InstallError> {
    let paths = dirs.paths_for(name);
    let mut removed = Vec::new();
    for path in [paths.socket, paths.bridge, paths.container] {
        match std::fs::remove_file(&path) {
            Ok(()) => removed.push(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(InstallError::Io { path, source }),
        }
    }
    removed.extend(remove_lastgood(name, dirs));
    Ok(removed)
}

pub fn remove_lastgood(name: &Name, dirs: &InstallDirs) -> Vec<PathBuf> {
    let dir = dirs.lastgood_dir(name);
    let mut removed = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if std::fs::remove_file(&path).is_ok() {
                removed.push(path);
            }
        }
    }
    let _ = std::fs::remove_dir(&dir);
    removed
}

pub fn restore_lastgood(name: &Name, dirs: &InstallDirs) -> Result<Vec<PathBuf>, InstallError> {
    let dir = dirs.lastgood_dir(name);
    let paths = dirs.paths_for(name);
    let mut restored = Vec::new();

    for target in [&paths.socket, &paths.bridge, &paths.container] {
        let Some(file) = target.file_name() else {
            continue;
        };
        let source = dir.join(file);
        let Ok(content) = std::fs::read(&source) else {
            continue;
        };
        std::fs::write(target, content).map_err(|source| InstallError::Io {
            path: target.clone(),
            source,
        })?;
        restored.push(target.clone());
    }

    Ok(restored)
}

pub fn orphans(dirs: &InstallDirs, live: &[Name]) -> Vec<Name> {
    let Ok(entries) = std::fs::read_dir(&dirs.lastgood) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = Name::new(entry.file_name().to_string_lossy().to_string()).ok()?;
            (!live.contains(&name)).then_some(name)
        })
        .collect()
}

fn write_file(path: &Path, content: &str) -> Result<(), InstallError> {
    std::fs::write(path, content).map_err(|source| InstallError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
