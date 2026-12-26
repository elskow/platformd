use crate::runtime::workloads::State;
use platform_domain::App;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct BackupPlan {
    pub name: String,
    pub hour: u8,
    pub keep: u32,
    pub volumes: Vec<String>,
}

pub fn plans(apps: impl Iterator<Item = App>) -> Vec<BackupPlan> {
    apps.filter_map(|app| {
        let backup = app.backup?;
        Some(BackupPlan {
            name: app.name.to_string(),
            hour: backup.hour,
            keep: backup.keep,
            volumes: app.volumes.iter().map(|v| v.name.clone()).collect(),
        })
    })
    .collect()
}

pub fn count_archives(root: &Path, name: &str) -> usize {
    std::fs::read_dir(root.join(name)).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "gz"))
            .count()
    })
}

#[derive(Debug)]
pub struct RunOutcome {
    pub archive: Option<PathBuf>,
    pub pruned: usize,
    pub error: Option<String>,
}

pub fn due(plan: &BackupPlan, state: &State, now: u64) -> bool {
    let hour = (now % 86_400) / 3_600;
    if u8::try_from(hour).unwrap_or(u8::MAX) != plan.hour {
        return false;
    }
    match state.backups.get(&plan.name) {
        None => true,
        Some(last) => now.saturating_sub(*last) >= 3_600,
    }
}

pub fn run(plan: &BackupPlan, root: &Path, now: u64) -> RunOutcome {
    if plan.volumes.is_empty() {
        return RunOutcome {
            archive: None,
            pruned: 0,
            error: Some("no named volumes to back up".into()),
        };
    }
    let dir = root.join(&plan.name);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return RunOutcome {
            archive: None,
            pruned: 0,
            error: Some(format!("{}: {e}", dir.display())),
        };
    }

    let stamp = timestamp(now);
    let archive = dir.join(format!("{stamp}.tar.gz"));

    match export_volumes(&plan.volumes, &archive) {
        Ok(()) => RunOutcome {
            archive: Some(archive),
            pruned: prune(&dir, plan.keep),
            error: None,
        },
        Err(error) => RunOutcome {
            archive: None,
            pruned: 0,
            error: Some(error),
        },
    }
}

pub fn run_due(
    desired: &platform_domain::DesiredState,
    state: &mut State,
    root: &Path,
    now: u64,
) -> Vec<String> {
    let plans = plans(desired.apps.iter().map(|checked| checked.app.clone()));
    let mut lines = Vec::new();
    for plan in &plans {
        if !due(plan, state, now) {
            continue;
        }
        let outcome = run(plan, root, now);
        match (&outcome.archive, &outcome.error) {
            (Some(archive), _) => {
                state.backups.insert(plan.name.clone(), now);
                lines.push(format!(
                    "{}: {} ({} pruned)",
                    plan.name,
                    archive.display(),
                    outcome.pruned
                ));
            }
            (None, Some(error)) => lines.push(format!("{}: {error}", plan.name)),
            (None, None) => {}
        }
    }
    lines
}

fn export_volumes(volumes: &[String], archive: &Path) -> Result<(), String> {
    let podman = crate::runtime::preflight::resolve("podman")
        .ok_or_else(|| "podman is not installed; backups need it to export volumes".to_string())?;
    let gzip = crate::runtime::preflight::resolve("gzip")
        .ok_or_else(|| "gzip is not installed; backups are stored compressed".to_string())?;

    if volumes.len() == 1 {
        return stream_volume(&podman, &gzip, &volumes[0], archive);
    }

    let parent = archive.parent().unwrap_or_else(|| Path::new("."));
    let stem = archive
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.tar.gz")
        .trim_end_matches(".tar.gz");
    for volume in volumes {
        let target = parent.join(format!("{stem}-{volume}.tar.gz"));
        stream_volume(&podman, &gzip, volume, &target)?;
    }
    Ok(())
}

fn stream_volume(podman: &Path, gzip: &Path, volume: &str, archive: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let tmp = archive.with_extension("tar.gz.tmp");
    let file = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;

    let mut exporter = Command::new(podman)
        .args(["volume", "export", volume])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run podman: {e}"))?;

    let export_stdout = exporter
        .stdout
        .take()
        .ok_or_else(|| "podman volume export stdout unavailable".to_string())?;

    let compressor = Command::new(gzip)
        .arg("-c")
        .stdin(Stdio::from(export_stdout))
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            let _ = exporter.kill();
            let _ = exporter.wait();
            let _ = std::fs::remove_file(&tmp);
            format!("cannot run gzip: {e}")
        })?;

    let export_out = exporter
        .wait_with_output()
        .map_err(|e| format!("cannot wait for podman: {e}"))?;
    let gzip_out = compressor
        .wait_with_output()
        .map_err(|e| format!("cannot wait for gzip: {e}"))?;

    if !export_out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(String::from_utf8_lossy(&export_out.stderr)
            .trim()
            .to_string());
    }
    if !gzip_out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(String::from_utf8_lossy(&gzip_out.stderr)
            .trim()
            .to_string());
    }
    std::fs::rename(&tmp, archive).map_err(|e| format!("{}: {e}", archive.display()))
}

pub fn prune(dir: &Path, keep: u32) -> usize {
    let mut archives: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "gz"))
            .collect(),
        Err(_) => return 0,
    };
    archives.sort();
    let excess = archives
        .len()
        .saturating_sub(usize::try_from(keep).unwrap_or(usize::MAX));
    let mut removed = 0;
    for archive in archives.into_iter().take(excess) {
        if std::fs::remove_file(&archive).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn timestamp(now: u64) -> String {
    let secs = now % 86_400;
    let days = now / 86_400;
    format!(
        "{days:05}-{:02}{:02}{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}
