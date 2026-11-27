use platform_core::{Duration, Mem, Name, Profile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppForm {
    pub name: String,
    pub kind: String,
    pub health: String,
    pub links: String,
    pub deployment: String,
    pub profile: String,
    pub image: String,
    pub port: String,
    pub mem: String,
    pub cpu: String,
    pub idle_timeout: String,
    pub cold_start_budget: String,
    pub health_path: String,
    pub env_file: bool,
    pub volumes: Vec<VolumeForm>,
    pub backup_hour: String,
    pub backup_keep: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VolumeForm {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YamlApp {
    pub name: String,
    #[serde(skip_serializing_if = "is_default_kind", default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_health", skip_serializing_if = "is_default_health")]
    pub health: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    pub profile: String,
    pub image: String,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_f32"
    )]
    pub cpu: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle_timeout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cold_start_budget: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_file: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub volumes: Vec<YamlVolume>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<YamlBackup>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YamlVolume {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct YamlBackup {
    pub hour: u8,
    pub keep: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YamlDocument {
    pub apps: Vec<YamlApp>,
}

impl AppForm {
    pub fn blank() -> Self {
        AppForm {
            kind: "web".into(),
            health: "http".into(),
            links: String::new(),
            deployment: String::new(),
            profile: "go".into(),
            port: String::new(),
            mem: "64MiB".into(),
            cpu: "0.25".into(),
            idle_timeout: "10m".into(),
            cold_start_budget: "15s".into(),
            health_path: "/healthz".into(),
            ..AppForm::default()
        }
    }

    pub fn from_yaml(raw: &str) -> Result<Vec<(String, AppForm)>, String> {
        let document: YamlDocument = serde_yaml::from_str(raw).map_err(|e| e.to_string())?;
        Ok(document
            .apps
            .into_iter()
            .map(|app| (app.name.clone(), AppForm::from_yaml_app(app)))
            .collect())
    }

    pub fn from_yaml_app(app: YamlApp) -> AppForm {
        let (hour, keep) = match app.backup {
            Some(backup) => (backup.hour.to_string(), backup.keep.to_string()),
            None => (String::new(), String::new()),
        };
        AppForm {
            name: app.name,
            kind: app.kind,
            health: app.health,
            links: app.links.join(", "),
            deployment: app.deployment.unwrap_or_default(),
            profile: app.profile,
            image: app.image,
            port: app.port.to_string(),
            mem: app.mem.unwrap_or_else(|| "64MiB".into()),
            cpu: app
                .cpu
                .map(|v| v.to_string())
                .unwrap_or_else(|| "0.25".into()),
            idle_timeout: app.idle_timeout.unwrap_or_else(|| "600s".into()),
            cold_start_budget: app.cold_start_budget.unwrap_or_else(|| "15s".into()),
            health_path: app.health_path.unwrap_or_else(|| "/healthz".into()),
            env_file: app.env_file.is_some(),
            volumes: app
                .volumes
                .into_iter()
                .map(|v| VolumeForm {
                    name: v.name,
                    path: v.path,
                })
                .collect(),
            backup_hour: hour,
            backup_keep: keep,
        }
    }

    pub fn to_yaml_app(&self) -> Result<YamlApp, String> {
        let name = Name::new(self.name.clone()).map_err(|e| e.to_string())?;
        if !Profile::ALL.iter().any(|p| p.label() == self.profile) {
            return Err(format!(
                "profile must be one of: {}",
                Profile::ALL
                    .iter()
                    .map(|p| p.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let kind = match self.kind.as_str() {
            "web" => platform_core::Kind::Web,
            "service" => platform_core::Kind::Service,
            "job" => platform_core::Kind::Job,
            other => return Err(format!("kind must be web, service or job, got {other:?}")),
        };
        let health = match self.health.as_str() {
            "http" => platform_core::Health::Http,
            "tcp" => platform_core::Health::Tcp,
            "none" => platform_core::Health::None,
            other => return Err(format!("health must be http, tcp or none, got {other:?}")),
        };
        let port: u16 = self
            .port
            .trim()
            .parse()
            .map_err(|_| format!("port must be a number, got {:?}", self.port))?;
        let declared = platform_core::DeclaredPort::new(port).map_err(|e| e.to_string())?;
        if !declared.fits(kind) {
            return Err(format!(
                "port {port} does not suit a {} workload: {}",
                kind.label(),
                declared.range_hint(kind)
            ));
        }
        if !matches!(
            (kind, health),
            (platform_core::Kind::Web, platform_core::Health::Http)
                | (platform_core::Kind::Service, platform_core::Health::Tcp)
                | (platform_core::Kind::Service, platform_core::Health::None)
                | (platform_core::Kind::Job, platform_core::Health::None)
        ) {
            return Err(format!(
                "a {} workload cannot use {} health",
                kind.label(),
                health.label()
            ));
        }
        if platform_core::Image::new(self.image.clone()).is_err() {
            return Err(format!(
                "image {:?} must be pinned by a sha256 digest, e.g. repo/app:tag@sha256:...",
                self.image
            ));
        }
        let mem_raw = self.mem.trim();
        if !mem_raw.is_empty() {
            Mem::parse(mem_raw).map_err(|e| e.to_string())?;
        }
        if !self.cpu.trim().is_empty() {
            let cpu: f32 = self
                .cpu
                .trim()
                .parse()
                .map_err(|_| format!("cpu must be a number, got {:?}", self.cpu))?;
            if cpu <= 0.0 || cpu > platform_core::MAX_CPU {
                return Err(format!("cpu must be > 0 and <= {}", platform_core::MAX_CPU));
            }
        }
        if !self.idle_timeout.trim().is_empty() {
            Duration::parse(self.idle_timeout.trim()).map_err(|e| e.to_string())?;
        }
        if !self.cold_start_budget.trim().is_empty() {
            Duration::parse(self.cold_start_budget.trim()).map_err(|e| e.to_string())?;
        }
        let hour: u8 = if self.backup_hour.trim().is_empty() {
            0
        } else {
            self.backup_hour
                .trim()
                .parse()
                .map_err(|_| format!("backup hour must be 0-23, got {:?}", self.backup_hour))?
        };
        let keep: u32 = if self.backup_keep.trim().is_empty() {
            0
        } else {
            self.backup_keep
                .trim()
                .parse()
                .map_err(|_| format!("backup keep must be >= 1, got {:?}", self.backup_keep))?
        };
        let volumes = self
            .volumes
            .iter()
            .filter(|v| !v.name.trim().is_empty() || !v.path.trim().is_empty())
            .map(|v| YamlVolume {
                name: v.name.trim().to_string(),
                path: v.path.trim().to_string(),
            })
            .collect();
        Ok(YamlApp {
            name: name.to_string(),
            kind: self.kind.clone(),
            health: self.health.clone(),
            links: self
                .links
                .split(',')
                .map(str::trim)
                .filter(|link| !link.is_empty())
                .map(str::to_string)
                .collect(),
            deployment: {
                let trimmed = self.deployment.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            },
            profile: self.profile.clone(),
            image: self.image.trim().to_string(),
            port,
            mem: Some(mem_raw.to_string()),
            cpu: self.cpu.trim().parse::<f32>().ok(),
            idle_timeout: Some(self.idle_timeout.trim().to_string()),
            cold_start_budget: Some(self.cold_start_budget.trim().to_string()),
            health_path: Some(self.health_path.trim().to_string()),
            env_file: if self.env_file {
                Some(format!("{}.env", self.name))
            } else {
                None
            },
            volumes,
            backup: if self.backup_hour.trim().is_empty() && self.backup_keep.trim().is_empty() {
                None
            } else {
                Some(YamlBackup { hour, keep })
            },
        })
    }
}

pub fn render_yaml(apps: &[YamlApp]) -> String {
    let document = YamlDocument {
        apps: apps.to_vec(),
    };
    serde_yaml::to_string(&document).expect("yaml")
}

fn default_kind() -> String {
    "web".into()
}

fn is_default_kind(kind: &String) -> bool {
    kind == "web"
}

fn default_health() -> String {
    "http".into()
}

fn is_default_health(health: &String) -> bool {
    health == "http"
}

fn deserialize_f32<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<f32>, D::Error> {
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw.as_deref() {
        None => Ok(None),
        Some(text) => text
            .trim()
            .parse::<f32>()
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

pub fn replace_or_insert(apps: &mut Vec<YamlApp>, app: YamlApp) {
    if let Some(existing) = apps.iter_mut().find(|a| a.name == app.name) {
        *existing = app;
    } else {
        apps.push(app);
    }
}

pub fn remove_named(apps: &mut Vec<YamlApp>, name: &str) -> bool {
    let before = apps.len();
    apps.retain(|a| a.name != name);
    apps.len() != before
}
