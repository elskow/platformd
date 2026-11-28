use platform_core::App;
use platform_runtime::workloads::State;
use std::path::{Path, PathBuf};
use std::process::Command;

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

pub struct RunOutcome {
    pub workload: String,
    pub archive: Option<PathBuf>,
    pub pruned: usize,
    pub error: Option<String>,
}

pub fn due(plan: &BackupPlan, state: &State, now: u64) -> bool {
    let hour = (now % 86_400) / 3_600;
    if hour as u8 != plan.hour {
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

    match export(plan, &archive) {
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

fn export(plan: &BackupPlan, archive: &Path) -> Result<(), String> {
    let podman = platform_runtime::preflight::resolve("podman")
        .ok_or_else(|| "podman is not installed; backups need it to export volumes".to_string())?;
    let output = Command::new(podman)
        .arg("volume")
        .arg("export")
        .args(plan.volumes.iter())
        .output()
        .map_err(|e| format!("cannot run podman: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let gzip = platform_runtime::preflight::resolve("gzip")
        .ok_or_else(|| "gzip is not installed; backups are stored compressed".to_string())?;
    let compressed = Command::new(gzip)
        .arg("-c")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            if let Some(stdin) = child.stdin.as_mut() {
                stdin.write_all(&output.stdout)?;
            }
            child.wait_with_output()
        })
        .map_err(|e| format!("cannot run gzip: {e}"))?;

    if !compressed.status.success() {
        return Err(String::from_utf8_lossy(&compressed.stderr)
            .trim()
            .to_string());
    }
    std::fs::write(archive, &compressed.stdout).map_err(|e| format!("{}: {e}", archive.display()))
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
    let excess = archives.len().saturating_sub(keep as usize);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(hour: u8, keep: u32) -> BackupPlan {
        BackupPlan {
            name: "go-hello".into(),
            hour,
            keep,
            volumes: vec!["data".into()],
        }
    }

    #[test]
    fn due_only_in_the_configured_hour() {
        let state = State::default();
        let at_3am = 3 * 3600;
        assert!(due(&plan(3, 7), &state, at_3am));
        assert!(!due(&plan(4, 7), &state, at_3am));
    }

    #[test]
    fn not_due_twice_in_the_same_hour() {
        let mut state = State::default();
        state.backups.insert("go-hello".into(), 3 * 3600 + 60);
        assert!(!due(&plan(3, 7), &state, 3 * 3600 + 120));
        assert!(!due(&plan(3, 7), &state, 4 * 3600), "wrong hour");
    }

    #[test]
    fn due_again_the_next_day() {
        let mut state = State::default();
        state.backups.insert("go-hello".into(), 3 * 3600);
        let next_day = 86_400 + 3 * 3600;
        assert!(due(&plan(3, 7), &state, next_day));
    }

    #[test]
    fn stamp_is_stable_and_sortable() {
        let first = timestamp(86_400 * 3 + 3 * 3600);
        let second = timestamp(86_400 * 4 + 3 * 3600);
        assert!(first < second, "{first} should sort before {second}");
    }

    #[test]
    fn prune_keeps_the_newest() {
        let dir = std::env::temp_dir().join(format!("platform-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for stamp in ["00001-030000", "00002-030000", "00003-030000"] {
            std::fs::write(dir.join(format!("{stamp}.tar.gz")), b"x").unwrap();
        }
        assert_eq!(prune(&dir, 2), 1);
        let left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left.len(), 2);
        assert!(!left.iter().any(|name| name.starts_with("00001")));
    }

    #[test]
    fn missing_volumes_is_reported_not_ignored() {
        let dir = std::env::temp_dir().join(format!("platform-novol-{}", std::process::id()));
        let mut plan = plan(3, 7);
        plan.volumes.clear();
        let outcome = run(&plan, &dir, 3 * 3600);
        assert!(outcome.error.is_some());
    }
}
