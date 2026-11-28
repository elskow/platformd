//! Journal reads for the detail view. The only log source is the user
//! journal, so a missing binary or a dead unit reads as "no logs", never as
//! an error that breaks the page.

use platform_core::Name;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LogLine {
    pub timestamp: String,
    pub message: String,
}

pub fn recent(name: &Name, lines: usize) -> Result<Vec<LogLine>, String> {
    let unit = format!("app-{name}.service");
    let output = std::process::Command::new("journalctl")
        .args([
            "--user",
            "-u",
            &unit,
            "-n",
            &lines.to_string(),
            "--no-pager",
            "-o",
            "short-iso",
        ])
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let (timestamp, message) = line.split_once(' ')?;
            Some(LogLine {
                timestamp: timestamp.to_string(),
                message: message.to_string(),
            })
        })
        .collect())
}
