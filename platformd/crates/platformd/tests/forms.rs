use platform_domain::Violation;
use platformd::handler::form::{violation_field, FieldError, FormErrors};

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

#[expect(
    clippy::too_many_lines,
    reason = "one table of (violation, expected field, expected message) triples read top to bottom"
)]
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
                health: "http",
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
        (Violation::TooManyApps { limit: 24 }, "form"),
    ];
    for (violation, field) in cases {
        assert_eq!(violation_field(&violation), field, "{violation:?}");
    }
}
