use platform_core::Violation;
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
        Violation::BudgetExceeded { .. } => "form",
        Violation::PortKindMismatch { .. } => "port",
        Violation::HealthKindMismatch { .. } => "health",
        Violation::UnresolvedLink { .. }
        | Violation::SelfLink { .. }
        | Violation::CrossDeploymentLink { .. } => "links",
        Violation::DuplicateName { .. } => "name",
        Violation::DuplicatePort { .. } => "port",
        Violation::SpecTooLarge | Violation::TooManyApps => "form",
    }
}

pub fn violation_code(violation: &Violation) -> &'static str {
    match violation {
        Violation::DuplicateName { .. } | Violation::DuplicatePort { .. } => "duplicate",
        Violation::BudgetExceeded { .. } => "budget",
        Violation::UnresolvedLink { .. }
        | Violation::SelfLink { .. }
        | Violation::CrossDeploymentLink { .. } => "link",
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
        Violation::SpecTooLarge | Violation::TooManyApps => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_error_wins_per_field() {
        let mut errors = FormErrors::field("port", "format", "first".to_string());
        errors.push(FieldError {
            field: "port".to_string(),
            code: "range",
            message: "second".to_string(),
        });
        errors.push(FieldError {
            field: "name".to_string(),
            code: "required",
            message: "third".to_string(),
        });
        let map = errors.into_map();
        assert_eq!(map.get("port").map(String::as_str), Some("first"));
        assert_eq!(map.get("name").map(String::as_str), Some("third"));
    }

    #[test]
    fn display_joins_messages() {
        let mut errors = FormErrors::field("port", "format", "bad port".to_string());
        errors.push(FieldError {
            field: "mem".to_string(),
            code: "format",
            message: "bad mem".to_string(),
        });
        assert_eq!(errors.to_string(), "bad port; bad mem");
    }

    #[test]
    fn global_errors_land_on_the_form_field() {
        let errors = FormErrors::global("over budget".to_string());
        assert_eq!(errors.0[0].field, "form");
        assert_eq!(errors.to_string(), "over budget");
    }

    #[test]
    fn every_violation_maps_to_a_field() {
        let cases = [
            (
                Violation::MemBelowFloor {
                    name: "a".into(),
                    mib: 1,
                    profile: "go",
                    floor: 64,
                },
                "mem",
            ),
            (
                Violation::CpuOutOfRange {
                    name: "a".into(),
                    cpu: 9.0,
                },
                "cpu",
            ),
            (
                Violation::IdleTimeoutOutOfRange {
                    name: "a".into(),
                    secs: 1,
                    min: 60,
                    max: 86_400,
                },
                "idle_timeout",
            ),
            (
                Violation::ColdStartOutOfRange {
                    name: "a".into(),
                    secs: 1,
                    min: 5,
                    max: 50,
                },
                "cold_start_budget",
            ),
            (Violation::BadHealthPath { name: "a".into() }, "health_path"),
            (
                Violation::SecretInEnv {
                    name: "a".into(),
                    key: "TOKEN".into(),
                },
                "env",
            ),
            (Violation::UnnamedVolume { name: "a".into() }, "volumes"),
            (
                Violation::RelativeVolumePath {
                    name: "a".into(),
                    path: "data".into(),
                },
                "volumes",
            ),
            (
                Violation::ReservedVolumePath {
                    name: "a".into(),
                    path: "/run/x".into(),
                },
                "volumes",
            ),
            (
                Violation::BadVolumeChars {
                    name: "a".into(),
                    what: "name",
                    value: "x\ny".into(),
                },
                "volumes",
            ),
            (
                Violation::BackupHourOutOfRange { name: "a".into() },
                "backup_hour",
            ),
            (
                Violation::BackupKeepOutOfRange { name: "a".into() },
                "backup_keep",
            ),
            (
                Violation::BudgetExceeded {
                    used: 2000,
                    limit: 1536,
                },
                "form",
            ),
            (
                Violation::PortKindMismatch {
                    name: "a".into(),
                    kind: "web",
                    port: 5432,
                    hint: "hint",
                },
                "port",
            ),
            (
                Violation::HealthKindMismatch {
                    name: "a".into(),
                    kind: "job",
                },
                "health",
            ),
            (
                Violation::UnresolvedLink {
                    name: "a".into(),
                    target: "b".into(),
                },
                "links",
            ),
            (Violation::SelfLink { name: "a".into() }, "links"),
            (
                Violation::CrossDeploymentLink {
                    name: "a".into(),
                    target: "b".into(),
                    deployment: "shop".into(),
                },
                "links",
            ),
            (Violation::DuplicateName("a".into()), "name"),
            (Violation::DuplicatePort(8101), "port"),
            (Violation::SpecTooLarge, "form"),
            (Violation::TooManyApps, "form"),
        ];
        for (violation, field) in cases {
            assert_eq!(violation_field(&violation), field, "{violation:?}");
        }
    }
}
