use crate::handler::form::{violation_code, violation_field, FieldError, FormErrors};
use platform_domain::{
    check_app_all, parse, App, Backup, DeclaredPort, Duration, Health, Image, Kind, Mem, Name,
    Profile, Volume,
};

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AppForm {
    pub name: String,
    pub kind: String,
    pub health: String,
    pub links: String,
    pub deployment: String,
    pub profile: String,
    pub image: String,
    pub port: String,
    pub target_port: String,
    pub command: String,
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

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct VolumeForm {
    pub name: String,
    pub path: String,
}
pub fn env_has_values(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return false;
        }
        line.split_once('=')
            .is_some_and(|(_, value)| !value.trim().is_empty())
    })
}

fn required_if_blank(raw: &str, fallback: &'static str) -> &'static str {
    if raw.trim().is_empty() {
        "required"
    } else {
        fallback
    }
}

impl AppForm {
    pub fn is_blank(&self) -> bool {
        self.name.trim().is_empty()
            && self.image.trim().is_empty()
            && self.port.trim().is_empty()
            && self.links.trim().is_empty()
            && self.health_path.trim().is_empty()
            && self.backup_hour.trim().is_empty()
            && self.backup_keep.trim().is_empty()
            && self.volumes.is_empty()
            && !self.env_file
    }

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
            target_port: app
                .target_port
                .map(|p| p.to_string())
                .unwrap_or_default(),
            command: platform_domain::join_command(&app.command),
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

    #[expect(
        clippy::too_many_lines,
        reason = "one flat decode pass over every form field, in the same order as the form"
    )]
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

        let profile = if let Some(profile) = Profile::ALL
            .iter()
            .find(|candidate| candidate.label() == self.profile)
            .copied()
        {
            Some(profile)
        } else {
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

        if let (Some(kind), Some(health)) = (kind, health) {
            if !kind.accepts_health(health) {
                errors.push(FieldError {
                    field: "health".to_string(),
                    code: "health_kind",
                    message: format!("{} apps cannot use {health:?} health checks", kind.label())
                        .to_lowercase(),
                });
            }
        }

        let declared = if let Ok(port) = self.port.trim().parse::<u16>() {
            match DeclaredPort::new(port) {
                Ok(declared) => match kind.as_ref() {
                    Some(kind) if !declared.fits(*kind) => {
                        errors.push(FieldError {
                            field: "port".to_string(),
                            code: "port_kind",
                            message: format!(
                                "port {port} does not suit a {} app: {}",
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
            }
        } else {
            errors.push(FieldError {
                field: "port".to_string(),
                code: required_if_blank(&self.port, "format"),
                message: format!("port must be a number, got {:?}", self.port),
            });
            None
        };

        let target_port = crate::handler::form::parse_target_port(&self.target_port, &mut errors);
        let command = crate::handler::form::parse_command_args(&self.command, &mut errors);

        let image = if self.image.trim().is_empty() {
            errors.push(FieldError {
                field: "image".to_string(),
                code: "required",
                message: "image is required".to_string(),
            });
            None
        } else if let Ok(image) = Image::new(self.image.trim().to_string()) {
            Some(image)
        } else {
            errors.push(FieldError {
                field: "image".to_string(),
                code: "digest",
                message: format!(
                    "image {:?} must be pinned by a sha256 digest, e.g. repo/app:tag@sha256:...",
                    self.image
                ),
            });
            None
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
            Some(platform_domain::DEFAULT_CPU)
        } else if let Ok(cpu) = self.cpu.trim().parse() {
            Some(cpu)
        } else {
            errors.push(FieldError {
                field: "cpu".to_string(),
                code: "format",
                message: format!("cpu must be a number, got {:?}", self.cpu),
            });
            None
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
        } else if let Ok(hour) = self.backup_hour.trim().parse() {
            Some(hour)
        } else {
            errors.push(FieldError {
                field: "backup_hour".to_string(),
                code: "format",
                message: format!("backup hour must be 0-23, got {:?}", self.backup_hour),
            });
            None
        };

        let keep: Option<u32> = if self.backup_keep.trim().is_empty() {
            Some(0)
        } else if let Ok(keep) = self.backup_keep.trim().parse() {
            Some(keep)
        } else {
            errors.push(FieldError {
                field: "backup_keep".to_string(),
                code: "format",
                message: format!("backup keep must be >= 1, got {:?}", self.backup_keep),
            });
            None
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

        if let (Some(profile), Some(mem)) = (profile, mem) {
            let floor = profile.mem_floor_mib();
            if mem.mib_value() < floor {
                errors.push(FieldError {
                    field: "mem".to_string(),
                    code: "range",
                    message: format!(
                        "memory {} is below the {}MiB floor for {} profile",
                        mem,
                        floor,
                        profile.label()
                    ),
                });
            }
        }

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
            target_port,
            command,
            mem: mem.expect("decode was clean"),
            cpu: cpu.expect("decode was clean"),
            idle_timeout: idle_timeout.expect("decode was clean"),
            cold_start_budget: cold_start_budget.expect("decode was clean"),
            health_path: self.health_path.trim().to_string(),
            env: std::collections::BTreeMap::new(),
            required_env: Vec::new(),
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
        let violations = check_app_all(&app);
        if !violations.is_empty() {
            for violation in violations {
                errors.push(FieldError {
                    field: violation_field(&violation).to_string(),
                    code: violation_code(&violation),
                    message: violation.to_string(),
                });
            }
            return Err(errors);
        }
        Ok(app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_value_is_not_a_secret() {
        assert!(env_has_values("PORT=5432\nPOSTGRES_PASSWORD="));
        assert!(env_has_values("POSTGRES_PASSWORD = hunter2"));
        assert!(!env_has_values("POSTGRES_PASSWORD="));
        assert!(!env_has_values("# POSTGRES_PASSWORD=secret\n"));
        assert!(!env_has_values(""));
    }

    #[test]
    fn a_blank_row_is_the_users_choice_not_an_error() {
        assert!(AppForm::default().is_blank());
        let mut filled = AppForm::blank();
        filled.name = "shop-web".into();
        assert!(!filled.is_blank(), "a named row is meant to be created");
    }
}
