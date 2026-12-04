use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug)]
pub struct Sources {
    pub yaml: String,
    pub commit: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum Identity {
    Platform,
    None,
}

pub fn local_source(home: &Path, apps_yaml_path: &str) -> Result<Sources, GitError> {
    let declared = Path::new(apps_yaml_path);
    let path = if declared.is_absolute() {
        declared.to_path_buf()
    } else {
        home.join(declared)
    };
    let yaml = std::fs::read_to_string(&path).map_err(|source| GitError::Io { path, source })?;
    Ok(Sources { yaml, commit: None })
}

pub fn sync(config: &crate::runtime::config::Git, workdir: &Path) -> Result<Sources, GitError> {
    let cloned = workdir.join(".git").exists();
    if !cloned {
        if let Some(parent) = workdir.parent() {
            std::fs::create_dir_all(parent).map_err(|source| GitError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let target = workdir.to_string_lossy().into_owned();
        run(
            None,
            &[
                "clone",
                "--quiet",
                "--branch",
                config.branch.as_str(),
                config.repo_url.as_str(),
                target.as_str(),
            ],
            Identity::None,
        )?;
    }

    // `-c maintenance.auto=false`: git would otherwise spawn a detached
    // `maintenance run --auto` after every fetch, once per tick.
    run(
        Some(workdir),
        &[
            "-c",
            "maintenance.auto=false",
            "fetch",
            "--quiet",
            "origin",
            &config.branch,
        ],
        Identity::None,
    )?;
    run(
        Some(workdir),
        &["reset", "--quiet", "--hard", "FETCH_HEAD"],
        Identity::None,
    )?;
    let after = run(Some(workdir), &["rev-parse", "HEAD"], Identity::None)?;

    let yaml_path = workdir.join(&config.apps_yaml_path);
    let yaml = std::fs::read_to_string(&yaml_path).map_err(|source| GitError::Io {
        path: yaml_path,
        source,
    })?;

    Ok(Sources {
        yaml,
        commit: Some(after),
    })
}

pub(crate) fn run(
    cwd: Option<&Path>,
    args: &[&str],
    identity: Identity,
) -> Result<String, GitError> {
    let binary = crate::runtime::preflight::resolve("git").ok_or(GitError::Missing)?;
    let mut command = Command::new(binary);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    command.args(args).env("GIT_TERMINAL_PROMPT", "0");
    if matches!(identity, Identity::Platform) {
        command
            .env("GIT_AUTHOR_NAME", "platformd")
            .env("GIT_AUTHOR_EMAIL", "platformd@console")
            .env("GIT_COMMITTER_NAME", "platformd")
            .env("GIT_COMMITTER_EMAIL", "platformd@console");
    }
    let output = command.output().map_err(GitError::Spawn)?;
    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(ToString::to_string).collect(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn checkout_dir(home: &Path) -> PathBuf {
    home.join(crate::runtime::config::STATE_DIR).join("repo")
}

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("git is not installed; install git so the console can read and commit apps.yaml")]
    Missing,
    #[error("cannot run git: {0}")]
    Spawn(std::io::Error),
    #[error("git failed: {stderr}")]
    Failed { args: Vec<String>, stderr: String },
}
