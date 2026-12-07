use super::ActivationError;
use platform_domain::{Name, UnitStatus};
use std::process::Command;

pub(super) fn run_output_owned(args: &[String]) -> Result<String, ActivationError> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(ActivationError::Spawn)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(super) fn parse(unit: &str, bridge: &str, restarts: &str) -> UnitStatus {
    let unit = unit.trim();
    UnitStatus {
        active: unit == "active",
        activating: unit == "activating",
        bridge_active: bridge.trim() == "active",
        restart_count: restarts.trim().parse().unwrap_or(0),
    }
}

pub(super) fn assemble(names: &[Name], raw: &str) -> Vec<(Name, UnitStatus)> {
    let mut states: std::collections::BTreeMap<&str, (&str, u32)> =
        std::collections::BTreeMap::new();
    let mut id: Option<&str> = None;
    let mut active: Option<&str> = None;
    let mut restarts: u32 = 0;
    for line in raw.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if let (Some(id), Some(active)) = (id.take(), active.take()) {
                states.insert(id, (active, restarts));
            }
            restarts = 0;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "Id" => id = Some(value),
            "ActiveState" => active = Some(value),
            "NRestarts" => restarts = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for name in names {
        let service = format!("app-{name}.service");
        let bridge = format!("app-{name}-bridge.service");
        let (Some((active, restarts)), Some((bridge, _))) =
            (states.get(service.as_str()), states.get(bridge.as_str()))
        else {
            continue;
        };
        out.push((
            name.clone(),
            UnitStatus {
                active: *active == "active",
                activating: *active == "activating",
                bridge_active: *bridge == "active",
                restart_count: *restarts,
            },
        ));
    }
    out
}
