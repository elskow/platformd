use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const ENV_MODE: u32 = 0o600;

#[derive(Debug, thiserror::Error)]
pub enum EnvFileError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub fn path(root: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.starts_with('.')
    {
        return None;
    }
    Some(root.join(format!("{name}.env")))
}

pub fn read(root: &Path, name: &str) -> String {
    let Some(path) = path(root, name) else {
        return String::new();
    };
    std::fs::read_to_string(path).unwrap_or_default()
}

pub fn write(root: &Path, name: &str, content: &str) -> Result<PathBuf, EnvFileError> {
    let Some(path) = path(root, name) else {
        return Err(EnvFileError::Io {
            path: root.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("invalid env name {name:?}"),
            ),
        });
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| EnvFileError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(&path, content.as_bytes()).map_err(|source| EnvFileError::Io {
        path: path.clone(),
        source,
    })?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(ENV_MODE)).map_err(
        |source| EnvFileError::Io {
            path: path.clone(),
            source,
        },
    )?;
    Ok(path)
}
