use platform_core::Name;
pub use platform_core::{has_flapped, UnitStatus, FAILURE_THRESHOLD, FAILURE_WINDOW_SECS};
use std::process::Command;

pub fn inspect(name: &Name) -> Result<UnitStatus, String> {
    let state = run(&["--user", "is-active", &format!("app-{name}.service")])?;
    let bridge = run(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
    let restarts = run(&[
        "--user",
        "show",
        &format!("app-{name}.service"),
        "--property=NRestarts",
        "--value",
    ])?;
    Ok(UnitStatus::parse(&state, &bridge, &restarts))
}

pub fn bridge_is_active(name: &Name) -> Result<bool, String> {
    let output = run(&["--user", "is-active", &format!("app-{name}-bridge.service")])?;
    Ok(output.trim() == "active")
}

fn run(args: &[&str]) -> Result<String, String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("systemctl: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
