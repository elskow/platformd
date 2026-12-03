use std::path::Path;

pub fn write_private(path: &Path, raw: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    let written = std::fs::write(&tmp, raw)
        .and_then(|()| set_private(&tmp))
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        // A failed chmod or rename must not leave a state file behind at the
        // default mode, nor an orphan the operator has to hunt for.
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

#[cfg(unix)]
fn set_private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
