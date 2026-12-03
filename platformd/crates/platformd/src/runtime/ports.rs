use platform_domain::Name;
use platform_domain::Port;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Ports(BTreeMap<Name, Port>);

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
    #[error("port for life: {name} was assigned {recorded}, spec says {requested}")]
    PortChanged {
        name: Name,
        recorded: u16,
        requested: u16,
    },
    #[error("port {port} already belongs to {owner}")]
    PortTaken { port: u16, owner: Name },
}

impl Ports {
    pub fn load(path: &Path) -> Result<Self, PortError> {
        let Ok(file) = std::fs::File::open(path) else {
            return Ok(Ports::default());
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
        Ok(Ports(table))
    }

    pub fn enforce<'a>(
        &self,
        apps: impl IntoIterator<Item = &'a platform_domain::App>,
    ) -> Result<Vec<(Name, Port)>, PortError> {
        let mut new_entries = Vec::new();
        for app in apps {
            let Some(managed) = app.port.managed() else {
                continue;
            };
            if let Some(recorded) = self.0.get(&app.name) {
                if recorded.get() != app.port.get() {
                    return Err(PortError::PortChanged {
                        name: app.name.clone(),
                        recorded: recorded.get(),
                        requested: app.port.get(),
                    });
                }
                continue;
            }
            if let Some((owner, _)) = self.0.iter().find(|(_, port)| port.get() == app.port.get()) {
                return Err(PortError::PortTaken {
                    port: app.port.get(),
                    owner: owner.clone(),
                });
            }
            new_entries.push((app.name.clone(), managed));
        }
        Ok(new_entries)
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

    pub fn get(&self, name: &Name) -> Option<Port> {
        self.0.get(name).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Name, &Port)> {
        self.0.iter()
    }
}
