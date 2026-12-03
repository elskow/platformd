use std::path::Path;

/// Exports a workload's named volumes into one archive file.
///
/// The caller decides *when* to back up and *which* volumes; only the archiving
/// itself is a machine operation, so only that part is behind this trait.
pub trait Snapshots {
    fn export(&self, volumes: &[String], archive: &Path) -> Result<(), String>;
}
