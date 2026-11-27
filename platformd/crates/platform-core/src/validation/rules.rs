use crate::app::App;
use crate::kind::{Health, Kind};
use crate::validation::violation::{
    Violation, COLD_START_SECS, IDLE_TIMEOUT_SECS, MAX_CPU, MAX_HEALTH_PATH_BYTES, SECRET_KEY_HINTS,
};

pub fn mem_floor(app: &App) -> Result<(), Violation> {
    if app.mem.mib_value() >= app.profile.mem_floor_mib() {
        Ok(())
    } else {
        Err(Violation::mem_below_floor(app))
    }
}

pub fn cpu_limits(app: &App) -> Result<(), Violation> {
    if app.cpu > 0.0 && app.cpu <= MAX_CPU {
        Ok(())
    } else {
        Err(Violation::CpuOutOfRange {
            name: app.name.to_string(),
            cpu: app.cpu,
        })
    }
}

pub fn idle_timeout(app: &App) -> Result<(), Violation> {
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

pub fn cold_start_budget(app: &App) -> Result<(), Violation> {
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

pub fn port_matches_kind(app: &App) -> Result<(), Violation> {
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

pub fn health_matches_kind(app: &App) -> Result<(), Violation> {
    let fits = match (app.kind, app.health) {
        (Kind::Web, Health::Http) => true,
        (Kind::Web, _) => false,
        (Kind::Service, Health::Http) => false,
        (Kind::Service, Health::Tcp | Health::None) => true,
        (Kind::Job, Health::None) => true,
        (Kind::Job, _) => false,
    };
    if fits {
        Ok(())
    } else {
        Err(Violation::HealthKindMismatch {
            name: app.name.to_string(),
            kind: app.kind.label(),
        })
    }
}

pub fn health_path(app: &App) -> Result<(), Violation> {
    let path = &app.health_path;
    if path.starts_with('/') && path.len() <= MAX_HEALTH_PATH_BYTES {
        Ok(())
    } else {
        Err(Violation::BadHealthPath {
            name: app.name.to_string(),
        })
    }
}

pub fn no_secrets_in_env(app: &App) -> Result<(), Violation> {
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

pub fn volumes(app: &App) -> Result<(), Violation> {
    for volume in &app.volumes {
        if volume.name.trim().is_empty() {
            return Err(Violation::UnnamedVolume {
                name: app.name.to_string(),
            });
        }
        if !volume.path.starts_with('/') {
            return Err(Violation::RelativeVolumePath {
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
    }
    Ok(())
}

pub fn backup(app: &App) -> Result<(), Violation> {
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
