use crate::effects::snapshots::Snapshots;
use std::path::Path;
use std::process::Command;

/// Archives volumes with `podman volume export`, piped through `gzip`.
#[derive(Debug)]
pub struct Podman;

impl Snapshots for Podman {
    fn export(&self, volumes: &[String], archive: &Path) -> Result<(), String> {
        let podman = crate::runtime::preflight::resolve("podman").ok_or_else(|| {
            "podman is not installed; backups need it to export volumes".to_string()
        })?;
        let output = Command::new(podman)
            .arg("volume")
            .arg("export")
            .args(volumes)
            .output()
            .map_err(|e| format!("cannot run podman: {e}"))?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }

        let gzip = crate::runtime::preflight::resolve("gzip")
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
        std::fs::write(archive, &compressed.stdout)
            .map_err(|e| format!("{}: {e}", archive.display()))
    }
}
