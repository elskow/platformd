//! The apps.yaml form: HTML strings in, a validated [`App`] out.
//!
//! This module owns string parsing only — one field at a time, with a message
//! that names the field. Every rule lives in `platform_core::validation` and
//! is enforced by running it on the built app, so the form can never accept
//! something the reconciler would reject.

use platform_core::{
    check_app, parse, App, Backup, DeclaredPort, Duration, Health, Image, Kind, Mem, Name, Profile,
    Volume,
};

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
        let apps = parse(raw).map_err(|e| e.to_string())?;
        Ok(apps
            .into_iter()
            .map(|app| (app.name.to_string(), AppForm::from_app(&app)))
            .collect())
    }

    pub fn from_app(app: &App) -> AppForm {
        let (hour, keep) = match &app.backup {
            Some(backup) => (backup.hour.to_string(), backup.keep.to_string()),
            None => (String::new(), String::new()),
        };
        AppForm {
            name: app.name.to_string(),
            kind: app.kind.label().into(),
            health: app.health.label().into(),
            links: app
                .links
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            deployment: app.deployment_name().unwrap_or_default().into(),
            profile: app.profile.label().into(),
            image: app.image.as_str().into(),
            port: app.port.get().to_string(),
            mem: app.mem.to_string(),
            cpu: app.cpu.to_string(),
            idle_timeout: app.idle_timeout.to_string(),
            cold_start_budget: app.cold_start_budget.to_string(),
            health_path: app.health_path.clone(),
            env_file: app.env_file.is_some(),
            volumes: app
                .volumes
                .iter()
                .map(|v| VolumeForm {
                    name: v.name.clone(),
                    path: v.path.clone(),
                })
                .collect(),
            backup_hour: hour,
            backup_keep: keep,
        }
    }

    pub fn to_app(&self) -> Result<App, String> {
        let name = Name::new(self.name.clone()).map_err(|e| e.to_string())?;
        let profile = Profile::ALL
            .iter()
            .find(|p| p.label() == self.profile)
            .copied()
            .ok_or_else(|| {
                format!(
                    "profile must be one of: {}",
                    Profile::ALL
                        .iter()
                        .map(|p| p.label())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
        let kind = match self.kind.as_str() {
            "web" => Kind::Web,
            "service" => Kind::Service,
            "job" => Kind::Job,
            other => return Err(format!("kind must be web, service or job, got {other:?}")),
        };
        let health = match self.health.as_str() {
            "http" => Health::Http,
            "tcp" => Health::Tcp,
            "none" => Health::None,
            other => return Err(format!("health must be http, tcp or none, got {other:?}")),
        };
        let port: u16 = self
            .port
            .trim()
            .parse()
            .map_err(|_| format!("port must be a number, got {:?}", self.port))?;
        let declared = DeclaredPort::new(port).map_err(|e| e.to_string())?;
        if !declared.fits(kind) {
            return Err(format!(
                "port {port} does not suit a {} workload: {}",
                kind.label(),
                declared.range_hint(kind)
            ));
        }
        let image = Image::new(self.image.trim().to_string()).map_err(|_| {
            format!(
                "image {:?} must be pinned by a sha256 digest, e.g. repo/app:tag@sha256:...",
                self.image
            )
        })?;
        let links = self
            .links
            .split(',')
            .map(str::trim)
            .filter(|link| !link.is_empty())
            .map(|link| {
                Name::new(link.to_string())
                    .map_err(|e| format!("link {link:?} is not a valid name: {e}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let deployment = {
            let trimmed = self.deployment.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(
                    Name::new(trimmed.to_string())
                        .map_err(|e| format!("deployment {trimmed:?} is not a valid name: {e}"))?,
                )
            }
        };
        let mem = Mem::parse(self.mem.trim()).map_err(|e| e.to_string())?;
        let cpu = if self.cpu.trim().is_empty() {
            platform_core::DEFAULT_CPU
        } else {
            self.cpu
                .trim()
                .parse()
                .map_err(|_| format!("cpu must be a number, got {:?}", self.cpu))?
        };
        let idle_timeout = Duration::parse(self.idle_timeout.trim()).map_err(|e| e.to_string())?;
        let cold_start_budget =
            Duration::parse(self.cold_start_budget.trim()).map_err(|e| e.to_string())?;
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
            .map(|v| Volume {
                name: v.name.trim().to_string(),
                path: v.path.trim().to_string(),
            })
            .collect();
        let app = App {
            name,
            kind,
            health,
            links,
            deployment,
            profile,
            image,
            port: declared,
            mem,
            cpu,
            idle_timeout,
            cold_start_budget,
            health_path: self.health_path.trim().to_string(),
            env: std::collections::BTreeMap::new(),
            env_file: if self.env_file {
                Some(format!("{}.env", self.name))
            } else {
                None
            },
            volumes,
            backup: if self.backup_hour.trim().is_empty() && self.backup_keep.trim().is_empty() {
                None
            } else {
                Some(Backup { hour, keep })
            },
        };
        check_app(&app).map_err(|e| e.to_string())?;
        Ok(app)
    }
}
