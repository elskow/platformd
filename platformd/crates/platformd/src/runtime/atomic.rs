use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SERIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
enum Durability {
    Durable,
    Derived,
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_mode(path, bytes, None, Durability::Durable)
}

pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_mode(path, bytes, Some(0o600), Durability::Durable)
}

/// Derived files (snapshots, history, project caches) are rewritten from live
/// state and need atomic replacement, not a durability barrier.
pub fn write_atomic_derived(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_mode(path, bytes, None, Durability::Derived)
}

fn temp_path(path: &Path) -> std::path::PathBuf {
    let name = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("file");
    let serial = TMP_SERIAL.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.tmp-{}-{serial}", std::process::id()))
}

fn write_atomic_mode(
    path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
    durability: Durability,
) -> std::io::Result<()> {
    use std::io::Write as _;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = temp_path(path);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(m) = mode {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(m);
    }
    #[cfg(not(unix))]
    let _ = mode;

    let result = opts
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            if matches!(durability, Durability::Durable) {
                file.sync_all()?;
            }
            Ok(())
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
