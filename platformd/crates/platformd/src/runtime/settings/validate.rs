use super::{FleetSettings, ProjectsSettings, RetentionSettings, RuntimeSettings};
use std::collections::BTreeMap;

pub fn validate_and_normalize(
    settings: &mut RuntimeSettings,
) -> Result<(), BTreeMap<String, String>> {
    let mut errors = BTreeMap::new();
    normalize_endpoints(settings, &mut errors);
    validate_fleet(&settings.fleet, &mut errors);
    validate_projects(&settings.projects, &mut errors);
    validate_retention(&settings.retention, &mut errors);
    crate::runtime::branding::validate_branding(&mut settings.branding, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn normalize_endpoints(settings: &mut RuntimeSettings, errors: &mut BTreeMap<String, String>) {
    let suffix = settings.dns.suffix.trim().trim_matches('.');
    if suffix.is_empty() {
        settings.dns.suffix.clear();
    } else {
        match platform_domain::Host::new(suffix) {
            Ok(host) => settings.dns.suffix = host.to_string(),
            Err(_) => {
                errors.insert(
                    "dns.suffix".into(),
                    "must be empty or a valid domain name (e.g. example.com)".into(),
                );
            }
        }
    }

    if let Some(raw) = settings.api.public_url.take() {
        let trimmed = raw.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            let valid = (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                && trimmed.len() <= 512
                && !trimmed.bytes().any(|b| b.is_ascii_whitespace());
            if valid {
                settings.api.public_url = Some(trimmed.to_string());
            } else {
                errors.insert(
                    "api.public_url".into(),
                    "must be an http:// or https:// URL without spaces (max 512 chars)".into(),
                );
            }
        }
    }

    if let Some(ttl) = settings.api.session_ttl_secs {
        check_u64(
            errors,
            "api.session_ttl_secs",
            ttl,
            300,
            31_536_000,
            "seconds",
        );
    }
}

fn validate_fleet(fleet: &FleetSettings, errors: &mut BTreeMap<String, String>) {
    check_usize(errors, "fleet.max_apps", fleet.max_apps, 1, 256);
    check_u64(
        errors,
        "fleet.budget_mib",
        u64::from(fleet.budget_mib),
        64,
        1_048_576,
        "MiB",
    );
    let max_quota_mib = if fleet.enforce_limits {
        u64::from(fleet.budget_mib.max(32))
    } else {
        1_048_576
    };
    let max_quota_apps = if fleet.enforce_limits {
        fleet.max_apps.max(1)
    } else {
        256
    };
    check_u64(
        errors,
        "fleet.default_quota_mib",
        u64::from(fleet.default_quota_mib),
        32,
        max_quota_mib,
        if fleet.enforce_limits {
            "MiB (at most fleet budget)"
        } else {
            "MiB"
        },
    );
    check_usize(
        errors,
        "fleet.default_quota_apps",
        fleet.default_quota_apps,
        1,
        max_quota_apps,
    );
    check_u64(
        errors,
        "fleet.warm_after_secs",
        fleet.warm_after_secs,
        10,
        86_400,
        "seconds",
    );
}

fn validate_projects(proj: &ProjectsSettings, errors: &mut BTreeMap<String, String>) {
    check_u64(
        errors,
        "projects.poll_interval_secs",
        proj.poll_interval_secs,
        60,
        3_600,
        "seconds",
    );
    check_u64(
        errors,
        "projects.nix_timeout_secs",
        proj.nix_timeout_secs,
        10,
        3_600,
        "seconds",
    );
    check_u64(
        errors,
        "projects.build_timeout_secs",
        proj.build_timeout_secs,
        30,
        7_200,
        "seconds",
    );
    check_usize(
        errors,
        "projects.max_build_log_bytes",
        proj.max_build_log_bytes,
        4_096,
        16_777_216,
    );
    check_usize(
        errors,
        "projects.build_max_jobs",
        proj.build_max_jobs,
        1,
        16,
    );
    check_usize(errors, "projects.build_cores", proj.build_cores, 1, 64);
    if proj.build_mem_mib != 0 && !(128..=1_048_576).contains(&proj.build_mem_mib) {
        errors.insert(
            "projects.build_mem_mib".into(),
            "must be 0 (unlimited) or 128..=1048576 MiB".into(),
        );
    }
    check_u64(
        errors,
        "projects.build_cpu_percent",
        u64::from(proj.build_cpu_percent),
        0,
        6_400,
        "%",
    );
}

fn validate_retention(ret: &RetentionSettings, errors: &mut BTreeMap<String, String>) {
    check_u64(
        errors,
        "retention.nix_gc_interval_secs",
        ret.nix_gc_interval_secs,
        300,
        2_592_000,
        "seconds",
    );
    check_u64(
        errors,
        "retention.nix_gc_max_mib",
        ret.nix_gc_max_mib,
        0,
        10_485_760,
        "MiB",
    );
}

fn check_u64(
    errors: &mut BTreeMap<String, String>,
    key: &str,
    val: u64,
    min: u64,
    max: u64,
    unit: &str,
) {
    if !(min..=max).contains(&val) {
        errors.insert(
            key.into(),
            format!("must be between {min} and {max} {unit}"),
        );
    }
}

fn check_usize(
    errors: &mut BTreeMap<String, String>,
    key: &str,
    val: usize,
    min: usize,
    max: usize,
) {
    if !(min..=max).contains(&val) {
        errors.insert(key.into(), format!("must be between {min} and {max}"));
    }
}
