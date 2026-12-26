use crate::runtime::config::Config;
use std::path::{Path, PathBuf};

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
        crate::runtime::atomic::write_atomic(&self.path, yaml.as_bytes()).map_err(|source| {
            SpecError::Io {
                path: self.path.clone(),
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
