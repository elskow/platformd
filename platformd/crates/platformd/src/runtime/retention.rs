use crate::runtime::config::Retention;
use crate::runtime::install::InstallDirs;
use crate::runtime::projects::Projects;
use crate::runtime::workloads::State;
use platform_domain::Name;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
    Managed,
    FilesOnly,
}

#[derive(Debug, Default)]
pub struct Cleanup {
    pub purged: Vec<String>,
    pub errors: Vec<String>,
    pub images_removed: usize,
}

pub fn cleanup(
    settings: Retention,
    dirs: &InstallDirs,
    backups: &Path,
    live: &[Name],
    state: &mut State,
    runtime: Runtime,
    projects: Option<&Projects>,
) -> Cleanup {
    let mut cleanup = Cleanup::default();
    let live_names: BTreeSet<&str> = live.iter().map(Name::as_str).collect();
    state
        .retired
        .retain(|name, _| !live_names.contains(name.as_str()));

    let retired_images: Vec<String> = state
        .retired
        .values()
        .flat_map(|retired| retired.images.iter().cloned())
        .collect();
    if settings.data {
        purge_retired(dirs, backups, state, runtime, &mut cleanup);
        sweep_orphans(dirs, backups, &live_names, state, &mut cleanup);
        state.backups.retain(|name, _| {
            live_names.contains(name.as_str()) || state.retired.contains_key(name)
        });
    }
    if settings.images && runtime == Runtime::Managed {
        match prune_images(dirs, &retired_images, projects) {
            Ok(0) => {}
            Ok(removed) => {
                cleanup.images_removed = removed;
                cleanup.purged.push(format!("{removed} old image(s)"));
            }
            Err(error) => cleanup.errors.push(error),
        }
    }
    cleanup
}

fn purge_retired(
    dirs: &InstallDirs,
    backups: &Path,
    state: &mut State,
    runtime: Runtime,
    cleanup: &mut Cleanup,
) {
    let live_volumes = if runtime == Runtime::Managed {
        referenced_volumes(dirs)
    } else {
        BTreeSet::new()
    };
    let retired: Vec<(String, crate::runtime::install::RetiredApp)> = state
        .retired
        .iter()
        .map(|(name, artifacts)| (name.clone(), artifacts.clone()))
        .collect();
    for (name, artifacts) in retired {
        let mut notes = Vec::new();
        let mut errors = Vec::new();
        match remove_dir(&backups.join(&name)) {
            Ok(true) => notes.push("backups".to_string()),
            Ok(false) => {}
            Err(error) => errors.push(format!("backups: {error}")),
        }
        let mut removed_env = 0;
        for path in &artifacts.env_files {
            if !path.starts_with(dirs.env_dir()) {
                errors.push(format!("{}: outside the env root", path.display()));
                continue;
            }
            match remove_file(path) {
                Ok(true) => removed_env += 1,
                Ok(false) => {}
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
        if removed_env > 0 {
            notes.push(format!("{removed_env} env file(s)"));
        }
        if runtime == Runtime::Managed {
            match remove_container(&name) {
                Ok(true) => notes.push("container".to_string()),
                Ok(false) => {}
                Err(error) => errors.push(format!("container: {error}")),
            }
            let mut removed_volumes = 0;
            for volume in artifacts
                .volumes
                .iter()
                .filter(|volume| !live_volumes.contains(*volume))
            {
                match remove_volume(volume) {
                    Ok(true) => removed_volumes += 1,
                    Ok(false) => {}
                    Err(error) => errors.push(format!("volume {volume}: {error}")),
                }
            }
            if removed_volumes > 0 {
                notes.push(format!("{removed_volumes} volume(s)"));
            }
        }
        if errors.is_empty() {
            state.retired.remove(&name);
            state.backups.remove(&name);
            if !notes.is_empty() {
                cleanup.purged.push(format!("{name}: {}", notes.join(", ")));
            }
        } else {
            cleanup
                .errors
                .extend(errors.into_iter().map(|error| format!("{name}: {error}")));
        }
    }
}

fn sweep_orphans(
    dirs: &InstallDirs,
    backups: &Path,
    live: &BTreeSet<&str>,
    state: &mut State,
    cleanup: &mut Cleanup,
) {
    let Ok(entries) = std::fs::read_dir(backups) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(valid) = Name::new(name.clone()) else {
            continue;
        };
        if live.contains(name.as_str())
            || state.retired.contains_key(&name)
            || has_units(dirs, &valid)
        {
            continue;
        }
        match remove_dir(&entry.path()) {
            Ok(true) => cleanup.purged.push(format!("{name}: orphaned backups")),
            Ok(false) => {}
            Err(error) => cleanup
                .errors
                .push(format!("{name}: orphaned backups: {error}")),
        }
    }
    let root = dirs.env_dir();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(name) = file.strip_suffix(".env") else {
            continue;
        };
        let Ok(valid) = Name::new(name.to_string()) else {
            continue;
        };
        if live.contains(name) || state.retired.contains_key(name) || has_units(dirs, &valid) {
            continue;
        }
        match remove_file(&entry.path()) {
            Ok(true) => cleanup.purged.push(format!("{name}: orphaned env file")),
            Ok(false) => {}
            Err(error) => cleanup
                .errors
                .push(format!("{name}: orphaned env file: {error}")),
        }
    }
}

fn has_units(dirs: &InstallDirs, name: &Name) -> bool {
    let paths = dirs.paths_for(name);
    paths.all().iter().any(|path| path.exists())
}

fn remove_dir(path: &Path) -> Result<bool, String> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

fn remove_file(path: &Path) -> Result<bool, String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

fn referenced_volumes(dirs: &InstallDirs) -> BTreeSet<String> {
    let mut volumes = BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(&dirs.containers) else {
        return volumes;
    };
    for entry in entries.flatten() {
        if entry
            .path()
            .extension()
            .is_none_or(|ext| ext != "container")
        {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        for line in raw.lines() {
            if let Some(value) = line.strip_prefix("Volume=") {
                if let Some((volume, _)) = value.split_once(':') {
                    volumes.insert(volume.to_string());
                }
            }
        }
    }
    volumes
}

fn remove_container(name: &str) -> Result<bool, String> {
    let podman = podman("podman")?;
    let output = run(&podman, &["rm", "-f", &format!("systemd-app-{name}")])?;
    Ok(output.status.success())
}

fn remove_volume(name: &str) -> Result<bool, String> {
    let podman = podman("podman")?;
    let output = run(&podman, &["volume", "rm", "--", name])?;
    if output.status.success() {
        return Ok(true);
    }
    let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
    if stderr.contains("no such volume") || stderr.contains("not found") {
        return Ok(false);
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
}

fn prune_images(
    dirs: &InstallDirs,
    retired_images: &[String],
    projects: Option<&Projects>,
) -> Result<usize, String> {
    let _publish_guard = projects.map(Projects::lock_publish);
    let podman = podman(projects.map_or("podman", Projects::podman_bin))?;
    let mut references = unit_images(dirs);
    references.extend(container_images(&podman)?);
    if let Some(projects) = projects {
        references.extend(projects.published_images());
    }
    let mut managed: BTreeSet<String> = references.iter().map(|image| repository(image)).collect();
    for image in retired_images {
        managed.insert(repository(image));
    }
    let keep = image_ids(&podman, &references)?;
    let listing = run(
        &podman,
        &["images", "--format", "{{.Id}}|{{.Tag}}|{{.Repository}}"],
    )?;
    if !listing.status.success() {
        return Err(format!(
            "podman images: {}",
            String::from_utf8_lossy(&listing.stderr).trim()
        ));
    }
    let candidates: Vec<String> =
        prunable(&String::from_utf8_lossy(&listing.stdout), &keep, &managed)
            .into_iter()
            .filter(|id| !keep.contains(id))
            .collect();
    if candidates.is_empty() {
        return Ok(0);
    }
    let mut args = vec!["rmi".to_string()];
    args.extend(candidates.iter().cloned());
    let output = run_owned(&podman, &args)?;
    if output.status.success() {
        return Ok(candidates.len());
    }
    let mut removed = 0;
    for id in candidates {
        if run(&podman, &["rmi", &id])?.status.success() {
            removed += 1;
        }
    }
    Ok(removed)
}

fn prunable(
    listing: &str,
    keep: &BTreeSet<String>,
    managed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let rows: Vec<(&str, &str, &str)> = listing
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            Some((parts.next()?, parts.next()?, parts.next()?))
        })
        .collect();
    let is_managed = |repository: &str| {
        managed.contains(repository) || repository.starts_with(platform_domain::image::LOCAL_PREFIX)
    };
    let outside: BTreeSet<&str> = rows
        .iter()
        .filter(|(_, tag, repository)| *tag != "<none>" && !is_managed(repository))
        .map(|(id, _, _)| *id)
        .collect();
    rows.iter()
        .filter(|(id, _, repo)| is_managed(repo) && !outside.contains(id) && !keep.contains(*id))
        .map(|(id, _, _)| (*id).to_string())
        .collect()
}

fn repository(reference: &str) -> String {
    let reference = reference.split('@').next().unwrap_or(reference);
    match reference.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => repo.to_string(),
        _ => reference.to_string(),
    }
}

fn unit_images(dirs: &InstallDirs) -> BTreeSet<String> {
    let mut images = BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(&dirs.containers) else {
        return images;
    };
    for entry in entries.flatten() {
        if entry
            .path()
            .extension()
            .is_none_or(|ext| ext != "container")
        {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        for line in raw.lines() {
            if let Some(image) = line.strip_prefix("Image=") {
                if !image.is_empty() {
                    images.insert(image.to_string());
                }
            }
        }
    }
    images
}

fn container_images(podman: &Path) -> Result<BTreeSet<String>, String> {
    let output = run(podman, &["ps", "-a", "--format", "{{.Image}}"])?;
    if !output.status.success() {
        return Err(format!(
            "podman ps: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|image| !image.is_empty())
        .map(str::to_string)
        .collect())
}

fn image_ids(podman: &Path, references: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    if references.is_empty() {
        return Ok(BTreeSet::new());
    }
    let mut args = vec![
        "image".to_string(),
        "inspect".to_string(),
        "--format".to_string(),
        "{{.Id}}".to_string(),
    ];
    args.extend(references.iter().cloned());
    let output = run_owned(podman, &args)?;
    let mut ids = BTreeSet::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let id = line.trim();
        if !id.is_empty() {
            ids.insert(id.to_string());
        }
    }
    Ok(ids)
}

fn run_owned(podman: &Path, args: &[String]) -> Result<Output, String> {
    Command::new(podman)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run podman: {error}"))
}

fn run(podman: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new(podman)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run podman: {error}"))
}

fn podman(bin: &str) -> Result<PathBuf, String> {
    crate::runtime::preflight::resolve(bin)
        .ok_or_else(|| "podman is not installed; cannot prune runtime data".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_or_untagged_images_outside_the_keep_set_are_prunable() {
        let keep = BTreeSet::from(["current".to_string()]);
        let listing = "current|<none>|ghcr.io/x/app\nold|<none>|ghcr.io/x/app\nbase|docker.io/library/alpine:3|docker.io/library/alpine\nold|<none>|ghcr.io/x/app\nmulti|<none>|ghcr.io/x/app\nmulti|ghcr.io/x/app:1|ghcr.io/x/app\norphan|abc|localhost/platformd/p9-dead00-web\n";
        assert_eq!(
            prunable(
                listing,
                &keep,
                &BTreeSet::from(["ghcr.io/x/app".to_string()])
            ),
            BTreeSet::from(["old".to_string(), "multi".to_string(), "orphan".to_string()])
        );
    }
}
