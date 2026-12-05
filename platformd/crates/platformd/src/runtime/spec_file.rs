use crate::runtime::config::Config;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecFile {
    path: PathBuf,
}

impl SpecFile {
    pub fn open(config: &Config, home: &Path) -> Self {
        let declared = Path::new(&config.spec.path);
        Self {
            path: if declared.is_absolute() {
                declared.to_path_buf()
            } else {
                home.join(declared)
            },
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read(&self) -> Result<String, SpecError> {
        std::fs::read_to_string(&self.path).map_err(|source| SpecError::Io {
            path: self.path.clone(),
            source,
        })
    }

    pub fn write(&self, yaml: &str) -> Result<(), SpecError> {
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent).map_err(|source| SpecError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        let tmp = tmp_path(&self.path);
        std::fs::write(&tmp, yaml).map_err(|source| SpecError::Io {
            path: tmp.clone(),
            source,
        })?;
        std::fs::rename(&tmp, &self.path).map_err(|source| SpecError::Io {
            path: self.path.clone(),
            source,
        })
    }
}

pub fn revision(raw: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in raw.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn tmp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "apps.yaml".into());
    let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.tmp-{}-{serial}", std::process::id()))
}

#[derive(Debug, thiserror::Error)]
pub enum SpecError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
