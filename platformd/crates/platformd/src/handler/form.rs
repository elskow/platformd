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

pub fn violation_field(violation: &Violation) -> &'static str {
    match violation {
        Violation::MemBelowFloor { .. } => "mem",
        Violation::CpuOutOfRange { .. } => "cpu",
        Violation::IdleTimeoutOutOfRange { .. } => "idle_timeout",
        Violation::ColdStartOutOfRange { .. } => "cold_start_budget",
        Violation::BadHealthPath { .. } => "health_path",
        Violation::SecretInEnv { .. } => "env",
        Violation::UnnamedVolume { .. }
        | Violation::RelativeVolumePath { .. }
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
        Violation::DuplicateName { .. } | Violation::DuplicatePort { .. } => "duplicate",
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
        | Violation::RelativeVolumePath { .. }
        | Violation::ReservedVolumePath { .. }
        | Violation::BadVolumeChars { .. } => "format",
        Violation::UnnamedVolume { .. } => "required",
        Violation::SpecTooLarge | Violation::TooManyApps { .. } => "unknown",
    }
}
