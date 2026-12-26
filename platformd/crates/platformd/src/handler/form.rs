use platform_domain::Violation;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormErrors(pub Vec<FieldError>);

impl FormErrors {
    pub fn field(field: impl Into<String>, code: &'static str, message: String) -> Self {
        FormErrors(vec![FieldError {
            field: field.into(),
            code,
            message,
        }])
    }

    pub fn global(message: String) -> Self {
        Self::field("form", "unknown", message)
    }

    pub fn push(&mut self, error: FieldError) {
        self.0.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn into_map(self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for error in self.0 {
            map.entry(error.field).or_insert(error.message);
        }
        map
    }
}

impl fmt::Display for FormErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined = self
            .0
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        f.write_str(&joined)
    }
}

impl std::error::Error for FormErrors {}

pub fn parse_target_port(raw: &str, errors: &mut FormErrors) -> Option<u16> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    match s.parse::<u16>() {
        Ok(0) => {
            errors.push(FieldError {
                field: "target_port".into(),
                code: "range",
                message: "container port must be 1-65535".into(),
            });
            None
        }
        Ok(p) => Some(p),
        Err(_) => {
            errors.push(FieldError {
                field: "target_port".into(),
                code: "format",
                message: format!("container port must be a number, got {raw:?}"),
            });
            None
        }
    }
}

pub fn parse_command_args(raw: &str, errors: &mut FormErrors) -> Vec<String> {
    let s = raw.trim();
    if s.is_empty() {
        return Vec::new();
    }
    platform_domain::split_command(s).unwrap_or_else(|message| {
        errors.push(FieldError {
            field: "command".into(),
            code: "format",
            message,
        });
        Vec::new()
    })
}

pub fn violation_field(violation: &Violation) -> &'static str {
    match violation {
        Violation::MemBelowFloor { .. } => "mem",
        Violation::CpuOutOfRange { .. } => "cpu",
        Violation::IdleTimeoutOutOfRange { .. } => "idle_timeout",
        Violation::ColdStartOutOfRange { .. } => "cold_start_budget",
        Violation::BadHealthPath { .. } => "health_path",
        Violation::BadTargetPort { .. } => "target_port",
        Violation::BadCommand { .. } => "command",
        Violation::SecretInEnv { .. }
        | Violation::InvalidEnvKey { .. }
        | Violation::BadEnvValue { .. } => "env",
        Violation::UnnamedVolume { .. }
        | Violation::InvalidVolumeName { .. }
        | Violation::RelativeVolumePath { .. }
        | Violation::BadVolumePath { .. }
        | Violation::DuplicateVolumePath { .. }
        | Violation::ReservedVolumePath { .. }
        | Violation::BadVolumeChars { .. } => "volumes",
        Violation::BackupHourOutOfRange { .. } => "backup_hour",
        Violation::BackupKeepOutOfRange { .. } => "backup_keep",
        Violation::PortKindMismatch { .. } | Violation::DuplicatePort { .. } => "port",
        Violation::HealthKindMismatch { .. } => "health",
        Violation::UnresolvedLink { .. }
        | Violation::SelfLink { .. }
        | Violation::CrossDeploymentLink { .. }
        | Violation::LinkCycle { .. } => "links",
        Violation::DuplicateName { .. } => "name",
        Violation::BudgetExceeded { .. }
        | Violation::SpecTooLarge
        | Violation::TooManyApps { .. } => "form",
    }
}

pub fn violation_code(violation: &Violation) -> &'static str {
    match violation {
        Violation::DuplicateName { .. }
        | Violation::DuplicatePort { .. }
        | Violation::DuplicateVolumePath { .. } => "duplicate",
        Violation::BudgetExceeded { .. } => "budget",
        Violation::UnresolvedLink { .. }
        | Violation::SelfLink { .. }
        | Violation::CrossDeploymentLink { .. }
        | Violation::LinkCycle { .. } => "link",
        Violation::SecretInEnv { .. } => "secret",
        Violation::PortKindMismatch { .. } => "port_kind",
        Violation::HealthKindMismatch { .. } => "health_kind",
        Violation::MemBelowFloor { .. }
        | Violation::CpuOutOfRange { .. }
        | Violation::IdleTimeoutOutOfRange { .. }
        | Violation::ColdStartOutOfRange { .. }
        | Violation::BackupHourOutOfRange { .. }
        | Violation::BackupKeepOutOfRange { .. } => "range",
        Violation::BadHealthPath { .. }
        | Violation::BadTargetPort { .. }
        | Violation::BadCommand { .. }
        | Violation::InvalidEnvKey { .. }
        | Violation::BadEnvValue { .. }
        | Violation::InvalidVolumeName { .. }
        | Violation::RelativeVolumePath { .. }
        | Violation::BadVolumePath { .. }
        | Violation::ReservedVolumePath { .. }
        | Violation::BadVolumeChars { .. } => "format",
        Violation::UnnamedVolume { .. } => "required",
        Violation::SpecTooLarge | Violation::TooManyApps { .. } => "unknown",
    }
}
