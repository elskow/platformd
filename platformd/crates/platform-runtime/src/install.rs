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

pub fn is_current(rendered: &crate::units::Units, paths: &UnitPaths) -> bool {
    if let Some(socket) = &rendered.socket {
        if !std::fs::read_to_string(&paths.socket).is_ok_and(|have| &have == socket) {
            return false;
        }
    }
    if let Some(bridge) = &rendered.bridge {
        if !std::fs::read_to_string(&paths.bridge).is_ok_and(|have| &have == bridge) {
            return false;
        }
    }
    std::fs::read_to_string(&paths.container).is_ok_and(|have| have == rendered.container)
}

pub fn sync_deployments(
    dirs: &InstallDirs,
    commit: &str,
    live: &std::collections::BTreeMap<String, Vec<&App>>,
) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut swept = Vec::new();
    if let Err(e) = install_network(dirs, commit) {
        errors.push(format!("network unit: {e}"));
    }
    for (deployment, members) in live {
        if let Err(e) = install_deployment(dirs, commit, deployment, members) {
            errors.push(format!("deployment {deployment}: {e}"));
        }
    }
    if let Ok(entries) = std::fs::read_dir(&dirs.user_units) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(deployment) = name
                .strip_prefix("deployment-")
                .and_then(|rest| rest.strip_suffix(".target"))
            else {
                continue;
            };
            if !live.contains_key(deployment) {
                let _ = remove_deployment(dirs, deployment);
                swept.push(format!("deployment-{deployment}.target"));
            }
        }
    }
    (errors, swept)
}

pub fn sweep_orphaned_lastgood(dirs: &InstallDirs, live: &[Name]) -> Vec<String> {
    orphans(dirs, live)
        .iter()
        .filter_map(|name| {
            let removed = remove_lastgood(name, dirs);
            (!removed.is_empty()).then(|| format!("{name} ({} files)", removed.len()))
        })
        .collect()
}

pub fn unmanaged_units(dirs: &InstallDirs, live: &[Name]) -> Vec<String> {
    let mut found = Vec::new();
    collect_unit_names(&dirs.user_units, &mut found);
    collect_unit_names(&dirs.containers, &mut found);
    found.sort();
    found.dedup();
    found
        .into_iter()
        .filter(|name| !live.contains(name))
        .map(|name| name.to_string())
        .collect()
}

fn collect_unit_names(dir: &std::path::Path, out: &mut Vec<Name>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let base = file.strip_prefix("app-").and_then(|rest| {
            rest.strip_suffix("-bridge.service")
                .or_else(|| rest.strip_suffix(".socket"))
                .or_else(|| rest.strip_suffix(".service"))
                .or_else(|| rest.strip_suffix(".container"))
        });
        if let Some(base) = base {
            if let Ok(name) = Name::new(base) {
                out.push(name);
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use platform_core::Name;

    fn dirs(tag: &str) -> InstallDirs {
        let home =
            std::env::temp_dir().join(format!("platform-install-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        InstallDirs::under_home(&home)
    }

    fn app() -> App {
        serde_yaml::from_str(
            "name: shop-web\nprofile: go\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\n",
        )
        .expect("app")
    }

    #[test]
    fn current_means_every_rendered_file_matches() {
        let dirs = dirs("current");
        let app = app();
        let rendered = crate::units::render(&app, "c0ffee");
        let paths = dirs.paths_for(&app.name);
        assert!(!is_current(&rendered, &paths), "nothing installed yet");
        install(&app, &dirs, "c0ffee").expect("install");
        assert!(is_current(&rendered, &paths));
        std::fs::write(&paths.container, "drifted").unwrap();
        assert!(!is_current(&rendered, &paths), "drift must be detected");
    }

    #[test]
    fn sync_installs_live_targets_and_sweeps_dead_ones() {
        let dirs = dirs("sync");
        let app = app();
        install_deployment(&dirs, "c0ffee", "dead", &[&app]).expect("dead target");
        let live = [(String::from("shop"), vec![&app])]
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>();
        let (errors, swept) = sync_deployments(&dirs, "c0ffee", &live);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(swept, vec!["deployment-dead.target".to_string()]);
        assert!(dirs.deployment_target_path("shop").is_file());
        assert!(!dirs.deployment_target_path("dead").exists());
        assert!(dirs.network_unit_path().is_file());
    }

    #[test]
    fn sweep_removes_only_orphaned_lastgood() {
        let dirs = dirs("sweep");
        let live = Name::new("shop-web").unwrap();
        let dead = Name::new("retired").unwrap();
        for name in [&live, &dead] {
            let dir = dirs.lastgood_dir(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("app-x.container"), "unit").unwrap();
        }
        let swept = sweep_orphaned_lastgood(&dirs, std::slice::from_ref(&live));
        assert_eq!(swept.len(), 1);
        assert!(swept[0].starts_with("retired "), "{swept:?}");
        assert!(dirs.lastgood_dir(&live).is_dir());
        assert!(!dirs.lastgood_dir(&dead).join("app-x.container").exists());
    }

    #[test]
    fn unmanaged_units_lists_installed_but_undeclared_names() {
        let dirs = dirs("unmanaged");
        std::fs::create_dir_all(&dirs.user_units).unwrap();
        std::fs::create_dir_all(&dirs.containers).unwrap();
        std::fs::write(dirs.user_units.join("app-ghost.service"), "unit").unwrap();
        std::fs::write(dirs.user_units.join("app-ghost-bridge.service"), "unit").unwrap();
        std::fs::write(dirs.containers.join("app-ghost.container"), "unit").unwrap();
        std::fs::write(dirs.user_units.join("app-shop-web.socket"), "unit").unwrap();
        std::fs::write(dirs.containers.join("app-network.network"), "unit").unwrap();
        let live = Name::new("shop-web").unwrap();
        assert_eq!(
            unmanaged_units(&dirs, std::slice::from_ref(&live)),
            vec!["ghost".to_string()]
        );
    }
}
