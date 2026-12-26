use crate::app::App;
use crate::validation::violation::{
    Violation, COLD_START_SECS, IDLE_TIMEOUT_SECS, MAX_CPU, MAX_HEALTH_PATH_BYTES, MIN_CPU,
    SECRET_KEY_HINTS,
};

pub(crate) fn mem_floor(app: &App) -> Result<(), Violation> {
    if app.mem.mib_value() >= app.profile.mem_floor_mib() {
        Ok(())
    } else {
        Err(Violation::mem_below_floor(app))
    }
}

pub(crate) fn cpu_limits(app: &App) -> Result<(), Violation> {
    if app.cpu.is_finite() && app.cpu >= MIN_CPU && app.cpu <= MAX_CPU {
        Ok(())
    } else {
        Err(Violation::CpuOutOfRange {
            name: app.name.to_string(),
            cpu: app.cpu,
        })
    }
}

pub(crate) fn idle_timeout(app: &App) -> Result<(), Violation> {
    let secs = app.idle_timeout.secs_value();
    if IDLE_TIMEOUT_SECS.contains(&secs) {
        Ok(())
    } else {
        Err(Violation::IdleTimeoutOutOfRange {
            name: app.name.to_string(),
            secs,
            min: *IDLE_TIMEOUT_SECS.start(),
            max: *IDLE_TIMEOUT_SECS.end(),
        })
    }
}

pub(crate) fn cold_start_budget(app: &App) -> Result<(), Violation> {
    let secs = app.cold_start_budget.secs_value();
    if COLD_START_SECS.contains(&secs) {
        Ok(())
    } else {
        Err(Violation::ColdStartOutOfRange {
            name: app.name.to_string(),
            secs,
            min: *COLD_START_SECS.start(),
            max: *COLD_START_SECS.end(),
        })
    }
}

pub(crate) fn port_matches_kind(app: &App) -> Result<(), Violation> {
    if app.port.fits(app.kind) {
        Ok(())
    } else {
        Err(Violation::PortKindMismatch {
            name: app.name.to_string(),
            kind: app.kind.label(),
            port: app.port.get(),
            hint: app.port.range_hint(app.kind),
        })
    }
}

pub(crate) fn health_matches_kind(app: &App) -> Result<(), Violation> {
    if app.kind.accepts_health(app.health) {
        Ok(())
    } else {
        Err(Violation::HealthKindMismatch {
            name: app.name.to_string(),
            kind: app.kind.label(),
            health: app.health.label(),
        })
    }
}

pub(crate) fn health_path(app: &App) -> Result<(), Violation> {
    let path = &app.health_path;
    if super::violation::has_control_chars(path) || path.bytes().any(|b| b.is_ascii_whitespace()) {
        return Err(Violation::BadHealthPath {
            name: app.name.to_string(),
        });
    }
    if path.starts_with('/') && path.len() <= MAX_HEALTH_PATH_BYTES {
        Ok(())
    } else {
        Err(Violation::BadHealthPath {
            name: app.name.to_string(),
        })
    }
}

pub(crate) fn env_vars(app: &App) -> Result<(), Violation> {
    for (key, value) in &app.env {
        if !is_valid_env_key(key) {
            return Err(Violation::InvalidEnvKey {
                name: app.name.to_string(),
                key: key.clone(),
            });
        }
        if value.bytes().any(|b| matches!(b, b'\0' | b'\r' | b'\n')) {
            return Err(Violation::BadEnvValue {
                name: app.name.to_string(),
                key: key.clone(),
            });
        }
    }
    for key in &app.required_env {
        if !is_valid_env_key(key) {
            return Err(Violation::InvalidEnvKey {
                name: app.name.to_string(),
                key: key.clone(),
            });
        }
    }
    Ok(())
}

fn is_valid_env_key(key: &str) -> bool {
    let mut bytes = key.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn no_secrets_in_env(app: &App) -> Result<(), Violation> {
    let offending = app.env.keys().find(|key| {
        let lowercase = key.to_ascii_lowercase();
        SECRET_KEY_HINTS.iter().any(|hint| lowercase.contains(hint))
    });
    match offending {
        None => Ok(()),
        Some(key) => Err(Violation::SecretInEnv {
            name: app.name.to_string(),
            key: key.clone(),
        }),
    }
}

pub(crate) fn volumes(app: &App) -> Result<(), Violation> {
    let mut seen_paths = std::collections::BTreeSet::new();
    for volume in &app.volumes {
        if super::violation::has_control_chars(&volume.name) {
            return Err(Violation::BadVolumeChars {
                name: app.name.to_string(),
                what: "name",
                value: volume.name.clone(),
            });
        }
        if super::violation::has_control_chars(&volume.path) {
            return Err(Violation::BadVolumeChars {
                name: app.name.to_string(),
                what: "path",
                value: volume.path.clone(),
            });
        }
        if volume.name.trim().is_empty() {
            return Err(Violation::UnnamedVolume {
                name: app.name.to_string(),
            });
        }
        if !is_valid_volume_name(&volume.name) {
            return Err(Violation::InvalidVolumeName {
                name: app.name.to_string(),
                value: volume.name.clone(),
            });
        }
        if !volume.path.starts_with('/') {
            return Err(Violation::RelativeVolumePath {
                name: app.name.to_string(),
                path: volume.path.clone(),
            });
        }
        if !is_valid_volume_path(&volume.path) {
            return Err(Violation::BadVolumePath {
                name: app.name.to_string(),
                path: volume.path.clone(),
            });
        }
        if volume.path == "/run" || volume.path.starts_with("/run/") {
            return Err(Violation::ReservedVolumePath {
                name: app.name.to_string(),
                path: volume.path.clone(),
            });
        }
        if !seen_paths.insert(volume.path.as_str()) {
            return Err(Violation::DuplicateVolumePath {
                name: app.name.to_string(),
                path: volume.path.clone(),
            });
        }
    }
    Ok(())
}

fn is_valid_volume_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    let first = bytes[0];
    (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn is_valid_volume_path(path: &str) -> bool {
    if !path.starts_with('/')
        || path.contains(':')
        || path.contains('\\')
        || path.contains("//")
        || path.bytes().any(|b| b.is_ascii_whitespace())
    {
        return false;
    }
    let trimmed = path.strip_prefix('/').unwrap_or(path);
    if trimmed.is_empty() {
        return true;
    }
    trimmed
        .trim_end_matches('/')
        .split('/')
        .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

pub(crate) fn target_port(app: &App) -> Result<(), Violation> {
    if matches!(app.target_port, Some(0)) {
        return Err(Violation::BadTargetPort {
            name: app.name.to_string(),
        });
    }
    Ok(())
}

pub(crate) fn command(app: &App) -> Result<(), Violation> {
    for arg in &app.command {
        if arg.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
            return Err(Violation::BadCommand {
                name: app.name.to_string(),
            });
        }
    }
    Ok(())
}

pub(crate) fn backup(app: &App) -> Result<(), Violation> {
    let Some(backup) = &app.backup else {
        return Ok(());
    };
    if backup.hour > 23 {
        return Err(Violation::BackupHourOutOfRange {
            name: app.name.to_string(),
        });
    }
    if backup.keep == 0 {
        return Err(Violation::BackupKeepOutOfRange {
            name: app.name.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Health, Image, Kind, Name, Profile};

    fn fixture() -> App {
        App {
            name: Name::new("go-hello").unwrap(),
            kind: Kind::Web,
            deployment: None,
            profile: Profile::Generic,
            image: Image::new(format!("r/a@sha256:{}", "a".repeat(64))).unwrap(),
            port: crate::DeclaredPort::new(8101).unwrap(),
            target_port: None,
            command: Vec::new(),
            links: Vec::new(),
            health: Health::Http,
            mem: crate::Mem::mib(64),
            cpu: 0.25,
            idle_timeout: crate::Duration::secs(600),
            cold_start_budget: crate::Duration::secs(15),
            health_path: "/healthz".into(),
            env: std::collections::BTreeMap::new(),
            required_env: Vec::new(),
            env_file: None,
            volumes: Vec::new(),
            backup: None,
        }
    }

    #[test]
    fn health_path_with_a_newline_is_rejected() {
        let mut app = fixture();
        app.health_path = "/ok\n[Service]\nX=x".into();
        assert!(matches!(
            health_path(&app),
            Err(Violation::BadHealthPath { .. })
        ));
        assert!(health_path(&fixture()).is_ok());
    }

    #[test]
    fn volume_names_and_paths_with_controls_are_rejected() {
        for (name, path) in [("x\ny", "/data"), ("data", "/x\ny")] {
            let mut app = fixture();
            app.volumes = vec![crate::Volume {
                name: name.into(),
                path: path.into(),
            }];
            assert!(
                matches!(volumes(&app), Err(Violation::BadVolumeChars { .. })),
                "{name:?} {path:?}"
            );
        }
        let mut app = fixture();
        app.volumes = vec![crate::Volume {
            name: "data".into(),
            path: "/data".into(),
        }];
        assert!(volumes(&app).is_ok());
    }
}
