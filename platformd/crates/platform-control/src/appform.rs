use crate::form::{violation_code, violation_field, FieldError, FormErrors};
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
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileOption {
    pub label: String,
    pub floor: u32,
}
fn required_if_blank(raw: &str, fallback: &'static str) -> &'static str {
    if raw.trim().is_empty() {
        "required"
    } else {
        fallback
    }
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

    pub fn from_yaml(raw: &str) -> Result<Vec<(String, AppForm)>, FormErrors> {
        let apps = parse(raw).map_err(|e| FormErrors::global(e.to_string()))?;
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

    pub fn to_app(&self) -> Result<App, FormErrors> {
        let mut errors = FormErrors(Vec::new());

        let name = match Name::new(self.name.clone()) {
            Ok(name) => Some(name),
            Err(error) => {
                errors.push(FieldError {
                    field: "name".to_string(),
                    code: required_if_blank(&self.name, "format"),
                    message: error.to_string(),
                });
                None
            }
        };

        let profile = match Profile::ALL
            .iter()
            .find(|candidate| candidate.label() == self.profile)
            .copied()
        {
            Some(profile) => Some(profile),
            None => {
                errors.push(FieldError {
                    field: "profile".to_string(),
                    code: "format",
                    message: format!(
                        "profile must be one of: {}",
                        Profile::ALL
                            .iter()
                            .map(|candidate| candidate.label())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                });
                None
            }
        };

        let kind = match self.kind.as_str() {
            "web" => Some(Kind::Web),
            "service" => Some(Kind::Service),
            "job" => Some(Kind::Job),
            other => {
                errors.push(FieldError {
                    field: "kind".to_string(),
                    code: "format",
                    message: format!("kind must be web, service or job, got {other:?}"),
                });
                None
            }
        };

        let health = match self.health.as_str() {
            "http" => Some(Health::Http),
            "tcp" => Some(Health::Tcp),
            "none" => Some(Health::None),
            other => {
                errors.push(FieldError {
                    field: "health".to_string(),
                    code: "format",
                    message: format!("health must be http, tcp or none, got {other:?}"),
                });
                None
            }
        };

        let declared = match self.port.trim().parse::<u16>() {
            Ok(port) => match DeclaredPort::new(port) {
                Ok(declared) => match kind.as_ref() {
                    Some(kind) if !declared.fits(*kind) => {
                        errors.push(FieldError {
                            field: "port".to_string(),
                            code: "port_kind",
                            message: format!(
                                "port {port} does not suit a {} component: {}",
                                kind.label(),
                                declared.range_hint(*kind)
                            ),
                        });
                        None
                    }
                    _ => Some(declared),
                },
                Err(error) => {
                    errors.push(FieldError {
                        field: "port".to_string(),
                        code: "range",
                        message: error.to_string(),
                    });
                    None
                }
            },
            Err(_) => {
                errors.push(FieldError {
                    field: "port".to_string(),
                    code: required_if_blank(&self.port, "format"),
                    message: format!("port must be a number, got {:?}", self.port),
                });
                None
            }
        };

        let image = if self.image.trim().is_empty() {
            errors.push(FieldError {
                field: "image".to_string(),
                code: "required",
                message: "image is required".to_string(),
            });
            None
        } else {
            match Image::new(self.image.trim().to_string()) {
                Ok(image) => Some(image),
                Err(_) => {
                    errors.push(FieldError {
                        field: "image".to_string(),
                        code: "digest",
                        message: format!(
                            "image {:?} must be pinned by a sha256 digest, e.g. repo/app:tag@sha256:...",
                            self.image
                        ),
                    });
                    None
                }
            }
        };

        let mut links = Vec::new();
        for link in self
            .links
            .split(',')
            .map(str::trim)
            .filter(|link| !link.is_empty())
        {
            match Name::new(link.to_string()) {
                Ok(name) => links.push(name),
                Err(error) => errors.push(FieldError {
                    field: "links".to_string(),
                    code: "link",
                    message: format!("link {link:?} is not a valid name: {error}"),
                }),
            }
        }

        let deployment = {
            let trimmed = self.deployment.trim();
            if trimmed.is_empty() {
                None
            } else {
                match Name::new(trimmed.to_string()) {
                    Ok(name) => Some(name),
                    Err(error) => {
                        errors.push(FieldError {
                            field: "deployment".to_string(),
                            code: "format",
                            message: format!("deployment {trimmed:?} is not a valid name: {error}"),
                        });
                        None
                    }
                }
            }
        };

        let mem = match Mem::parse(self.mem.trim()) {
            Ok(mem) => Some(mem),
            Err(error) => {
                errors.push(FieldError {
                    field: "mem".to_string(),
                    code: required_if_blank(&self.mem, "format"),
                    message: error.to_string(),
                });
                None
            }
        };

        let cpu: Option<f32> = if self.cpu.trim().is_empty() {
            Some(platform_core::DEFAULT_CPU)
        } else {
            match self.cpu.trim().parse() {
                Ok(cpu) => Some(cpu),
                Err(_) => {
                    errors.push(FieldError {
                        field: "cpu".to_string(),
                        code: "format",
                        message: format!("cpu must be a number, got {:?}", self.cpu),
                    });
                    None
                }
            }
        };

        let idle_timeout = match Duration::parse(self.idle_timeout.trim()) {
            Ok(idle_timeout) => Some(idle_timeout),
            Err(error) => {
                errors.push(FieldError {
                    field: "idle_timeout".to_string(),
                    code: required_if_blank(&self.idle_timeout, "format"),
                    message: error.to_string(),
                });
                None
            }
        };

        let cold_start_budget = match Duration::parse(self.cold_start_budget.trim()) {
            Ok(cold_start_budget) => Some(cold_start_budget),
            Err(error) => {
                errors.push(FieldError {
                    field: "cold_start_budget".to_string(),
                    code: required_if_blank(&self.cold_start_budget, "format"),
                    message: error.to_string(),
                });
                None
            }
        };

        let hour: Option<u8> = if self.backup_hour.trim().is_empty() {
            Some(0)
        } else {
            match self.backup_hour.trim().parse() {
                Ok(hour) => Some(hour),
                Err(_) => {
                    errors.push(FieldError {
                        field: "backup_hour".to_string(),
                        code: "format",
                        message: format!("backup hour must be 0-23, got {:?}", self.backup_hour),
                    });
                    None
                }
            }
        };

        let keep: Option<u32> = if self.backup_keep.trim().is_empty() {
            Some(0)
        } else {
            match self.backup_keep.trim().parse() {
                Ok(keep) => Some(keep),
                Err(_) => {
                    errors.push(FieldError {
                        field: "backup_keep".to_string(),
                        code: "format",
                        message: format!("backup keep must be >= 1, got {:?}", self.backup_keep),
                    });
                    None
                }
            }
        };

        let volumes = self
            .volumes
            .iter()
            .filter(|volume| !volume.name.trim().is_empty() || !volume.path.trim().is_empty())
            .map(|volume| Volume {
                name: volume.name.trim().to_string(),
                path: volume.path.trim().to_string(),
            })
            .collect();

        if !errors.is_empty() {
            return Err(errors);
        }

        let app = App {
            name: name.expect("decode was clean"),
            kind: kind.expect("decode was clean"),
            health: health.expect("decode was clean"),
            links,
            deployment,
            profile: profile.expect("decode was clean"),
            image: image.expect("decode was clean"),
            port: declared.expect("decode was clean"),
            mem: mem.expect("decode was clean"),
            cpu: cpu.expect("decode was clean"),
            idle_timeout: idle_timeout.expect("decode was clean"),
            cold_start_budget: cold_start_budget.expect("decode was clean"),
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
                Some(Backup {
                    hour: hour.expect("decode was clean"),
                    keep: keep.expect("decode was clean"),
                })
            },
        };
        if let Err(violation) = check_app(&app) {
            return Err(FormErrors::field(
                violation_field(&violation),
                violation_code(&violation),
                violation.to_string(),
            ));
        }
        Ok(app)
    }
}
