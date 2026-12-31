use crate::runtime::units::{render_with_limits, ResourceLimits};
use platform_domain::{App, Name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct UnitPaths {
    pub container: PathBuf,
}

impl UnitPaths {
    pub fn all(&self) -> [&PathBuf; 1] {
        [&self.container]
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetiredApp {
    #[serde(default)]
    pub volumes: Vec<String>,
    #[serde(default)]
    pub env_files: Vec<PathBuf>,
    #[serde(default)]
    pub images: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct InstallDirs {
    pub containers: PathBuf,
    pub user_units: PathBuf,
    pub lastgood: PathBuf,
    home: PathBuf,
    env_files: PathBuf,
}

impl InstallDirs {
    pub fn under_home(home: &Path) -> Self {
        InstallDirs::from_config(home, &crate::runtime::config::Paths::default().env_files)
    }

    pub fn from_config(home: &Path, env_files: &Path) -> Self {
        InstallDirs {
            containers: home.join(".config/containers/systemd"),
            user_units: home.join(".config/systemd/user"),
            lastgood: home
                .join(crate::runtime::config::STATE_DIR)
                .join("lastgood"),
            home: home.to_path_buf(),
            env_files: env_files.to_path_buf(),
        }
    }

    pub fn env_dir(&self) -> PathBuf {
        self.home.join(&self.env_files)
    }

    pub fn env_file_dir(&self) -> String {
        let root = self.env_dir();
        match root.strip_prefix(&self.home) {
            Ok(rel) if rel.as_os_str().is_empty() => "%h".to_string(),
            Ok(rel) => format!("%h/{}", rel.to_string_lossy()),
            Err(_) => root.to_string_lossy().into_owned(),
        }
    }

    pub fn paths_for(&self, name: &Name) -> UnitPaths {
        UnitPaths {
            container: self.containers.join(format!("app-{name}.container")),
        }
    }

    pub fn legacy_socket_path(&self, name: &Name) -> PathBuf {
        self.user_units.join(format!("app-{name}.socket"))
    }

    pub fn legacy_bridge_path(&self, name: &Name) -> PathBuf {
        self.user_units.join(format!("app-{name}-bridge.service"))
    }

    pub fn network_unit_path(&self) -> PathBuf {
        self.containers
            .join(format!("{}.network", crate::runtime::units::NETWORK))
    }

    pub fn fleet_slice_path(&self) -> PathBuf {
        self.user_units.join(crate::runtime::units::FLEET_SLICE)
    }

    pub fn deployment_target_path(&self, deployment: &str) -> PathBuf {
        self.user_units
            .join(format!("deployment-{deployment}.target"))
    }

    pub fn lastgood_dir(&self, name: &Name) -> PathBuf {
        self.lastgood.join(name.as_str())
    }
}

/// Strip the generated `# rendered by platformd from apps.yaml @ ...` header line
/// so editing an unrelated app in `apps.yaml` does not trigger drift on unchanged units.
pub fn strip_revision_header(content: &str) -> &str {
    if content.starts_with("# rendered by platformd from apps.yaml @ ") {
        if let Some(pos) = content.find('\n') {
            return &content[pos + 1..];
        }
    }
    content
}

fn body_unchanged(path: &Path, desired: &str) -> bool {
    std::fs::read_to_string(path)
        .is_ok_and(|have| strip_revision_header(&have) == strip_revision_header(desired))
}

pub fn install_deployment(
    dirs: &InstallDirs,
    revision: &str,
    deployment: &str,
    members: &[&App],
) -> Result<(PathBuf, bool), InstallError> {
    let path = dirs.deployment_target_path(deployment);
    let content = crate::runtime::units::deployment_target(revision, deployment, members);
    if body_unchanged(&path, &content) {
        return Ok((path, false));
    }
    write_file(&path, &content)?;
    Ok((path, true))
}

pub fn remove_deployment(dirs: &InstallDirs, deployment: &str) -> Result<(), InstallError> {
    let path = dirs.deployment_target_path(deployment);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(InstallError::Io { path, source }),
    }
}

pub fn install_network(
    dirs: &InstallDirs,
    revision: &str,
) -> Result<(PathBuf, bool), InstallError> {
    let path = dirs.network_unit_path();
    let content = crate::runtime::units::network_unit(revision);
    if body_unchanged(&path, &content) {
        return Ok((path, false));
    }
    write_file(&path, &content)?;
    Ok((path, true))
}

pub fn install_fleet_slice(
    dirs: &InstallDirs,
    budget_mib: Option<u32>,
    revision: &str,
) -> Result<(PathBuf, bool), InstallError> {
    let path = dirs.fleet_slice_path();
    let content = crate::runtime::units::fleet_slice_unit(budget_mib, revision);
    if body_unchanged(&path, &content) {
        return Ok((path, false));
    }
    write_file(&path, &content)?;
    Ok((path, true))
}

pub fn install(app: &App, dirs: &InstallDirs, revision: &str) -> Result<UnitPaths, InstallError> {
    let slot = app
        .exposes_route()
        .then(|| platform_domain::Port::new(8100).expect("valid default slot"));
    install_with_links(
        app,
        dirs,
        revision,
        &BTreeMap::new(),
        &BTreeMap::new(),
        slot,
    )
}

pub fn install_with_links(
    app: &App,
    dirs: &InstallDirs,
    revision: &str,
    service_ports: &BTreeMap<&str, u16>,
    link_ports: &BTreeMap<&str, u16>,
    host_slot: Option<platform_domain::Port>,
) -> Result<UnitPaths, InstallError> {
    install_with_limits(
        app,
        dirs,
        revision,
        service_ports,
        link_ports,
        host_slot,
        ResourceLimits::Enforced,
    )
}

pub fn install_with_limits(
    app: &App,
    dirs: &InstallDirs,
    revision: &str,
    service_ports: &BTreeMap<&str, u16>,
    link_ports: &BTreeMap<&str, u16>,
    host_slot: Option<platform_domain::Port>,
    limits: ResourceLimits,
) -> Result<UnitPaths, InstallError> {
    let units = render_with_limits(
        app,
        revision,
        &dirs.env_file_dir(),
        service_ports,
        link_ports,
        host_slot,
        limits,
    );
    let paths = dirs.paths_for(&app.name);
    let lastgood = dirs.lastgood_dir(&app.name);

    for dir in [&dirs.containers, &dirs.user_units, &lastgood] {
        std::fs::create_dir_all(dir).map_err(|source| InstallError::Io {
            path: dir.clone(),
            source,
        })?;
    }

    for legacy in [
        dirs.legacy_socket_path(&app.name),
        dirs.legacy_bridge_path(&app.name),
    ] {
        remove_if_exists(&legacy);
        if let Some(name) = legacy.file_name() {
            remove_if_exists(&lastgood.join(name));
        }
    }
    let writes: Vec<(PathBuf, String)> = vec![(paths.container.clone(), units.container)];
    for (path, content) in &writes {
        write_file(path, content)?;
    }

    for (path, content) in &writes {
        let target = lastgood.join(path.file_name().unwrap_or_default());
        write_file(&target, content)?;
    }

    Ok(paths)
}

fn remove_if_exists(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub fn uninstall(name: &Name, dirs: &InstallDirs) -> Result<Vec<PathBuf>, InstallError> {
    let paths = dirs.paths_for(name);
    let mut removed = Vec::new();
    for path in paths.all().into_iter().chain([
        &dirs.legacy_socket_path(name),
        &dirs.legacy_bridge_path(name),
    ]) {
        match std::fs::remove_file(path) {
            Ok(()) => removed.push(path.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(InstallError::Io {
                    path: path.clone(),
                    source,
                })
            }
        }
    }
    removed.extend(remove_lastgood(name, dirs));
    Ok(removed)
}

pub fn artifacts(dirs: &InstallDirs, name: &Name) -> RetiredApp {
    let mut volumes = BTreeSet::new();
    let mut env_files = BTreeSet::new();
    let mut images = BTreeSet::new();
    if let Ok(entries) = std::fs::read_dir(dirs.lastgood_dir(name)) {
        for entry in entries.flatten() {
            let Ok(raw) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            for line in raw.lines() {
                if let Some(value) = line.strip_prefix("Volume=") {
                    if let Some((volume, _)) = value.split_once(':') {
                        if !volume.is_empty() {
                            volumes.insert(volume.to_string());
                        }
                    }
                }
                if let Some(value) = line.strip_prefix("Image=") {
                    let image = value.trim();
                    if !image.is_empty() {
                        images.insert(image.to_string());
                    }
                }
                if let Some(value) = line.strip_prefix("EnvironmentFile=") {
                    let expanded = value.replace("%h", &dirs.home.to_string_lossy());
                    let path = PathBuf::from(expanded);
                    if path.starts_with(dirs.env_dir()) {
                        env_files.insert(path);
                    }
                }
            }
        }
    }
    if let Some(path) = crate::runtime::envfiles::path(&dirs.env_dir(), name.as_str()) {
        if path.is_file() {
            env_files.insert(path);
        }
    }
    RetiredApp {
        volumes: volumes.into_iter().collect(),
        env_files: env_files.into_iter().collect(),
        images: images.into_iter().collect(),
    }
}

pub fn has_lastgood(dirs: &InstallDirs, name: &Name) -> bool {
    dirs.lastgood_dir(name).is_dir()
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

    for target in paths.all() {
        let Some(file) = target.file_name() else {
            continue;
        };
        let source = dir.join(file);
        match std::fs::read(&source) {
            Ok(content) => {
                crate::runtime::atomic::write_atomic(target, &content).map_err(|source| {
                    InstallError::Io {
                        path: target.clone(),
                        source,
                    }
                })?;
                restored.push(target.clone());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                remove_if_exists(target);
            }
            Err(source) => {
                return Err(InstallError::Io {
                    path: dir.join(file),
                    source,
                });
            }
        }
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

pub fn is_current(rendered: &crate::runtime::units::Units, paths: &UnitPaths) -> bool {
    body_unchanged(&paths.container, &rendered.container)
}

pub fn sync_deployments(
    dirs: &InstallDirs,
    network_revision: &str,
    revisions: &BTreeMap<String, String>,
    live: &BTreeMap<String, Vec<&App>>,
) -> (Vec<String>, Vec<String>, bool) {
    let mut errors = Vec::new();
    let mut swept = Vec::new();
    let mut changed = false;
    match install_network(dirs, network_revision) {
        Ok((_, did_change)) => changed |= did_change,
        Err(e) => errors.push(format!("network unit: {e}")),
    }
    for (deployment, members) in live {
        let revision = revisions
            .get(deployment)
            .map_or(network_revision, String::as_str);
        match install_deployment(dirs, revision, deployment, members) {
            Ok((_, did_change)) => changed |= did_change,
            Err(e) => errors.push(format!("deployment {deployment}: {e}")),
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
                changed = true;
            }
        }
    }
    (errors, swept, changed)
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

fn collect_unit_names(dir: &Path, out: &mut Vec<Name>) {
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
    crate::runtime::atomic::write_atomic(path, content.as_bytes()).map_err(|source| {
        InstallError::Io {
            path: path.to_path_buf(),
            source,
        }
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
