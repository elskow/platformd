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

#[cfg(test)]
mod tests {
    use super::*;

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("platform-env-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn write_creates_the_file_with_mode_0600() {
        let root = root("write");
        let path = write(&root, "go-hello", "K=v").expect("write");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "K=v");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, ENV_MODE, "env files must not be world-readable");
    }

    #[test]
    fn write_creates_missing_parents() {
        let root = root("parents").join("deep").join("nested");
        write(&root, "go-hello", "K=v").expect("write");
        assert!(root.join("go-hello.env").is_file());
    }

    #[test]
    fn read_returns_empty_for_a_missing_file() {
        let root = root("missing");
        assert_eq!(read(&root, "nope"), "");
    }

    #[test]
    fn round_trip_preserves_content() {
        let root = root("roundtrip");
        write(&root, "go-hello", "A=1\nB=2\n").expect("write");
        assert_eq!(read(&root, "go-hello"), "A=1\nB=2\n");
    }

    #[test]
    fn traversal_names_are_rejected() {
        let root = root("traversal");
        for evil in [
            "../escape",
            "..\\escape",
            "/abs",
            ".hidden",
            "..",
            "a/b",
            "",
        ] {
            assert_eq!(path(&root, evil), None, "{evil}");
            assert_eq!(read(&root, evil), "");
            assert!(write(&root, evil, "x").is_err(), "{evil}");
        }
        assert!(path(&root, "go-hello").is_some());
    }
}
