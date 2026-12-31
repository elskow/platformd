use crate::runtime::config::Config;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecFile {
    path: Arc<Path>,
}

impl SpecFile {
    pub fn open(config: &Config, home: &Path) -> Self {
        let declared = Path::new(&config.spec.path);
        let path = if declared.is_absolute() {
            declared.to_path_buf()
        } else {
            home.join(declared)
        };
        Self {
            path: Arc::from(path),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read(&self) -> Result<String, SpecError> {
        std::fs::read_to_string(self.path.as_ref()).map_err(|source| SpecError::Io {
            path: self.path.to_path_buf(),
            source,
        })
    }

    pub fn write(&self, yaml: &str) -> Result<(), SpecError> {
        crate::runtime::atomic::write_atomic(self.path.as_ref(), yaml.as_bytes()).map_err(|source| {
            SpecError::Io {
                path: self.path.to_path_buf(),
                source,
            }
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

#[derive(Debug, thiserror::Error)]
pub enum SpecError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
