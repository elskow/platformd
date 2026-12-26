use platform_domain::Name;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LogLine {
    pub timestamp: String,
    pub message: String,
}

#[derive(Debug, thiserror::Error)]
pub enum LogsError {
    #[error("cannot run journalctl: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("journalctl failed: {0}")]
    Failed(String),
}

pub fn recent(name: &Name, lines: usize) -> Result<Vec<LogLine>, LogsError> {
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
        .map_err(LogsError::Spawn)?;

    if !output.status.success() {
        return Err(LogsError::Failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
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

pub fn spawn_follow(name: &Name, lines: usize) -> Result<tokio::process::Child, LogsError> {
    let unit = format!("app-{name}.service");
    tokio::process::Command::new("journalctl")
        .args([
            "--user",
            "-u",
            &unit,
            "-n",
            &lines.to_string(),
            "-f",
            "--no-pager",
            "-o",
            "short-iso",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(LogsError::Spawn)
}
