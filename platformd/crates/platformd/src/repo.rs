//! Read, write and commit `apps.yaml` inside the deployment repo.
//!
//! The console forms serialize an `apps.yaml` document, validate it with the
//! same rules the reconciler uses, then commit it so the normal poll — or a
//! manual "Reconcile now" — applies it. Git remains the source of truth.

use std::path::Path;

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

    pub fn open(config: &crate::config::Config, home: &Path) -> Result<Self, RepoError> {
        let workdir = if config.git.repo_url.is_empty() {
            home.to_path_buf()
        } else {
            crate::git::checkout_dir(home)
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
        let out = self.git(vec!["status", "--porcelain"])?;
        Ok(!out.is_empty())
    }

    pub fn commit(&self, message: &str) -> Result<String, RepoError> {
        if self.git(vec!["status", "--porcelain"])?.is_empty() {
            return Ok(self.head());
        }
        self.git(vec!["add", "apps.yaml"])?;
        self.git_with_identity(vec!["commit", "-q", "-m", message])?;
        self.push()
    }

    pub fn push(&self) -> Result<String, RepoError> {
        let head = self.head();
        if self.workdir.join(".git").exists() {
            let remote = self.git(vec!["remote"]).unwrap_or_default();
            if !remote.trim().is_empty() {
                self.git(vec!["push", "-q", "origin", &self.branch])?;
            }
        }
        Ok(head)
    }

    pub fn head(&self) -> String {
        self.git(vec!["rev-parse", "--short", "HEAD"])
            .unwrap_or_default()
    }

    fn git_with_identity(&self, args: Vec<&str>) -> Result<String, RepoError> {
        let output = std::process::Command::new("git")
            .current_dir(&self.workdir)
            .args(&args)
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

    fn git(&self, args: Vec<&str>) -> Result<String, RepoError> {
        self.git_with_identity(args)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(tag: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("platform-repo-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = Repo::at(dir.join("repo"), "main");
        std::fs::create_dir_all(repo.yaml_path().parent().unwrap()).unwrap();
        repo.git(vec!["init", "-q"]).unwrap();
        std::fs::write(repo.yaml_path(), "apps: []\n").unwrap();
        repo.git(vec!["add", "."]).unwrap();
        repo.git_with_identity(vec!["commit", "-q", "-m", "init"])
            .unwrap();
        repo
    }

    #[test]
    fn round_trips_a_yaml_write() {
        let repo = temp_repo("roundtrip");
        write_yaml(&repo, "apps: []\n").unwrap();
        assert_eq!(repo.read().unwrap(), "apps: []\n");
    }

    #[test]
    fn commit_moves_head() {
        let repo = temp_repo("commit");
        let before = repo.head();
        write_yaml(&repo, "apps: []\n# changed\n").unwrap();
        repo.commit("change").unwrap();
        assert_ne!(repo.head(), before);
    }
}
