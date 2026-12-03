use crate::effects::snapshots::Snapshots;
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

#[derive(Debug)]
pub struct RunOutcome {
    pub workload: String,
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

pub fn run(plan: &BackupPlan, root: &Path, now: u64, snapshots: &dyn Snapshots) -> RunOutcome {
    if plan.volumes.is_empty() {
        return RunOutcome {
            workload: plan.name.clone(),
            archive: None,
            pruned: 0,
            error: Some("no named volumes to back up".into()),
        };
    }
    let dir = root.join(&plan.name);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return RunOutcome {
            workload: plan.name.clone(),
            archive: None,
            pruned: 0,
            error: Some(format!("{}: {e}", dir.display())),
        };
    }

    let stamp = timestamp(now);
    let archive = dir.join(format!("{stamp}.tar.gz"));

    match snapshots.export(&plan.volumes, &archive) {
        Ok(()) => RunOutcome {
            workload: plan.name.clone(),
            archive: Some(archive),
            pruned: prune(&dir, plan.keep),
            error: None,
        },
        Err(error) => RunOutcome {
            workload: plan.name.clone(),
            archive: None,
            pruned: 0,
            error: Some(error),
        },
    }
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
