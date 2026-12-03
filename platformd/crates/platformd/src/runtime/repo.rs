use std::path::Path;

#[derive(Debug)]
pub struct Repo {
    workdir: std::path::PathBuf,
    branch: String,
}

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("{path}: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("git is not installed; install git so the console can edit apps.yaml")]
    Missing,
    #[error("cannot run git: {0}")]
    Spawn(std::io::Error),
    #[error("git {args}: {stderr}")]
    Failed { args: String, stderr: String },
    #[error("working tree has uncommitted changes; commit or discard them first")]
    Dirty,
    #[error("refusing to remove the last workload")]
    LastApp,
}

impl Repo {
    pub fn at(workdir: impl Into<std::path::PathBuf>, branch: impl Into<String>) -> Self {
        Repo {
            workdir: workdir.into(),
            branch: branch.into(),
        }
    }

    pub fn open(config: &crate::runtime::config::Config, home: &Path) -> Result<Self, RepoError> {
        let workdir = if config.git.repo_url.is_empty() {
            home.to_path_buf()
        } else {
            crate::runtime::git::checkout_dir(home)
        };
        Ok(Repo::at(workdir, config.git.branch.clone()))
    }

    pub fn yaml_path(&self) -> std::path::PathBuf {
        self.workdir.join("apps.yaml")
    }

    pub fn read(&self) -> Result<String, RepoError> {
        std::fs::read_to_string(self.yaml_path()).map_err(|source| RepoError::Io {
            path: self.yaml_path(),
            source,
        })
    }

    pub fn is_dirty(&self) -> Result<bool, RepoError> {
        if !self.workdir.join(".git").exists() {
            return Ok(false);
        }
        let out = self.git(&["status", "--porcelain"])?;
        Ok(!out.is_empty())
    }

    pub fn commit(&self, message: &str) -> Result<String, RepoError> {
        if self.git(&["status", "--porcelain"])?.is_empty() {
            return Ok(self.head());
        }
        self.git(&["add", "apps.yaml"])?;
        self.git(&["commit", "-q", "-m", message])?;
        self.push()
    }

    pub fn push(&self) -> Result<String, RepoError> {
        let head = self.head();
        if self.workdir.join(".git").exists() {
            let remote = self.git(&["remote"]).unwrap_or_default();
            if !remote.trim().is_empty() {
                self.git(&["push", "-q", "origin", &self.branch])?;
            }
        }
        Ok(head)
    }

    pub fn head(&self) -> String {
        self.git(&["rev-parse", "--short", "HEAD"])
            .unwrap_or_default()
    }

    pub fn git(&self, args: &[&str]) -> Result<String, RepoError> {
        let binary = crate::runtime::preflight::resolve("git").ok_or(RepoError::Missing)?;
        let output = std::process::Command::new(binary)
            .current_dir(&self.workdir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_NAME", "platformd")
            .env("GIT_AUTHOR_EMAIL", "platformd@console")
            .env("GIT_COMMITTER_NAME", "platformd")
            .env("GIT_COMMITTER_EMAIL", "platformd@console")
            .output()
            .map_err(RepoError::Spawn)?;
        if !output.status.success() {
            return Err(RepoError::Failed {
                args: args.join(" "),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

pub fn write_yaml(repo: &Repo, yaml: &str) -> Result<(), RepoError> {
    let path = repo.yaml_path();
    let tmp = path.with_extension("yaml.new");
    std::fs::write(&tmp, yaml).map_err(|source| RepoError::Io {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| RepoError::Io { path, source })?;
    Ok(())
}
