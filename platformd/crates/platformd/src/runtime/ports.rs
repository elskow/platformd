use platform_domain::port::{PortConflict, Ports as Table};
use platform_domain::{Name, Port};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Ports(Table);

#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("{path1}: {source}")]
    Io {
        path1: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("malformed line {line:?} in {path}")]
    Malformed { path: PathBuf, line: String },
    #[error("duplicate name {0} in ports table")]
    DuplicateName(String),
    #[error(transparent)]
    Conflict(#[from] PortConflict),
}

impl Ports {
    pub fn load(path: &Path) -> Result<Self, PortError> {
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Ports::default()),
            Err(source) => {
                return Err(PortError::Io {
                    path1: path.to_path_buf(),
                    source,
                });
            }
        };
        let mut table = BTreeMap::new();
        for line in BufReader::new(file).lines() {
            let line = line.map_err(|source| PortError::Io {
                path1: path.to_path_buf(),
                source,
            })?;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (name, raw_port) = line.split_once(' ').ok_or_else(|| PortError::Malformed {
                path: path.to_path_buf(),
                line: line.to_string(),
            })?;
            let name = Name::new(name).map_err(|_| PortError::Malformed {
                path: path.to_path_buf(),
                line: line.to_string(),
            })?;
            let port = Port::new(raw_port.parse().map_err(|_| PortError::Malformed {
                path: path.to_path_buf(),
                line: line.to_string(),
            })?)
            .map_err(|_| PortError::Malformed {
                path: path.to_path_buf(),
                line: line.to_string(),
            })?;
            if table.insert(name.clone(), port).is_some() {
                return Err(PortError::DuplicateName(name.to_string()));
            }
        }
        Ok(Ports(Table::from(table)))
    }

    pub fn assign<'a>(
        &mut self,
        apps: impl IntoIterator<Item = &'a platform_domain::App>,
    ) -> Result<Vec<(Name, Port)>, PortError> {
        Ok(self.0.assign(apps)?)
    }

    pub fn preview_assign<'a>(
        &self,
        apps: impl IntoIterator<Item = &'a platform_domain::App>,
    ) -> Result<Self, PortError> {
        Ok(Ports(self.0.preview_assign(apps)?))
    }

    pub fn as_table(&self) -> &Table {
        &self.0
    }

    pub fn recorded(&self, name: &Name) -> Option<Port> {
        self.0.recorded(name)
    }

    pub fn values(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.values()
    }

    pub fn append(path: &Path, entries: &[(Name, Port)]) -> Result<(), PortError> {
        if entries.is_empty() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| PortError::Io {
                path1: parent.to_path_buf(),
                source,
            })?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|source| PortError::Io {
                path1: path.to_path_buf(),
                source,
            })?;
        for (name, port) in entries {
            writeln!(file, "{name} {}", port.get()).map_err(|source| PortError::Io {
                path1: path.to_path_buf(),
                source,
            })?;
        }
        Ok(())
    }

    pub fn remove(path: &Path, names: &[Name]) -> Result<usize, PortError> {
        if names.is_empty() || !path.exists() {
            return Ok(0);
        }
        let mut table = Self::load(path)?.0.into_map();
        let before = table.len();
        for name in names {
            table.remove(name);
        }
        let removed = before - table.len();
        if removed == 0 {
            return Ok(0);
        }
        let mut body = String::new();
        for (name, port) in &table {
            use std::fmt::Write as _;
            let _ = writeln!(body, "{name} {}", port.get());
        }
        crate::runtime::atomic::write_atomic(path, body.as_bytes()).map_err(|source| {
            PortError::Io {
                path1: path.to_path_buf(),
                source,
            }
        })?;
        Ok(removed)
    }
}
