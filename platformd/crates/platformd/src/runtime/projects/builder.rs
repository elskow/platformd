use crate::runtime::config::Config;
use platform_domain::{Image, Name, ProjectSource};
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::build::{normalize_log_line, short_commit, LogSink};
use super::nix::{kill_process_group, locate_timeout, Nix};
use super::nix_build::{expand_build_output, BuiltArchive};

const STDOUT_CAP: usize = 65_536;
const HEX_LEN: usize = 64;
const BASE_PATH: &str = "/usr/bin:/bin";

#[derive(Debug, Clone)]
pub struct Builder {
    nix: Nix,
    podman_bin: String,
    timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildFailure {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Loaded {
    Named(String),
    Id(String),
}

impl Loaded {
    fn reference(&self) -> &str {
        match self {
            Loaded::Named(name) | Loaded::Id(name) => name,
        }
    }
}

impl Builder {
    pub fn from_app_config(config: &Config) -> Self {
        Builder {
            nix: Nix::from_app_config(config),
            podman_bin: config.projects.podman_bin.clone(),
            timeout: Duration::from_secs(config.projects.build_timeout_secs.max(1)),
        }
    }

    pub fn podman_bin(&self) -> &str {
        &self.podman_bin
    }

    pub fn nix(&self) -> &Nix {
        &self.nix
    }

    pub fn image_exists(&self, reference: &str) -> bool {
        self.podman_exec(
            &["image", "inspect", "--format", "{{.Id}}", reference],
            None,
        )
        .is_ok_and(|stdout| !stdout.trim().is_empty())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "build inputs are distinct typed values passed from sync"
    )]
    pub fn build_archive(
        &self,
        source: &ProjectSource,
        component: &str,
        output: &str,
        commit: &str,
        token: Option<&str>,
        out_link: &Path,
        sink: &LogSink,
    ) -> Result<BuiltArchive, BuildFailure> {
        let expanded = expand_build_output(output);
        sink.line(format!(
            "{component}: nix build {expanded} at {}",
            short_commit(Some(commit))
        ));
        let archive = self
            .nix
            .build(
                &source.repo,
                &source.path,
                commit,
                output,
                token,
                out_link,
                sink,
            )
            .map_err(|error| BuildFailure {
                message: error.to_string(),
            })?;
        sink.line(format!("{component}: archive ready"));
        Ok(archive)
    }

    pub fn import_archive(
        &self,
        archive: &Path,
        app_prefix: &Name,
        component: &str,
        sink: &LogSink,
    ) -> Result<String, BuildFailure> {
        let app_name =
            Name::new(format!("{app_prefix}-{component}")).map_err(|error| BuildFailure {
                message: format!("{component}: {error}"),
            })?;
        sink.line(format!("{component}: loading image archive into podman"));
        let archive_str = archive.to_string_lossy();
        let load_out = self.podman_exec(&["load", "-i", &archive_str], Some(sink))?;
        let loaded = parse_loaded(&load_out).ok_or_else(|| BuildFailure {
            message: "podman load did not report a loaded image".to_string(),
        })?;
        let inspect_out = self.podman_exec(
            &[
                "image",
                "inspect",
                "--format",
                "{{.Id}}",
                loaded.reference(),
            ],
            Some(sink),
        )?;
        let hex = normalize_image_id(&inspect_out).ok_or_else(|| BuildFailure {
            message: "built image id was invalid".to_string(),
        })?;
        let target = Image::local(&app_name, hex).map_err(|error| BuildFailure {
            message: format!("built image id was invalid: {error}"),
        })?;
        self.podman_exec(&["tag", loaded.reference(), target.as_str()], Some(sink))?;
        // Only remove a named tag using the 2-arg form (`podman untag <image> <name>`).
        // Calling 1-arg `podman untag <id>` on an untagged image strips ALL tags including `target`.
        if let Loaded::Named(named) = &loaded {
            if named != target.as_str() {
                if let Err(err) = self.podman_exec(&["untag", target.as_str(), named], Some(sink)) {
                    sink.line(format!(
                        "{component}: warning: could not untag {named} ({})",
                        err.message
                    ));
                }
            }
        }
        sink.line(format!("{component}: tagged {}", target.as_str()));
        Ok(target.as_str().to_string())
    }

    pub fn prune_store_archive(&self, archive: &Path, component: &str, sink: &LogSink) {
        match self.nix.delete_store_path(archive) {
            Ok(()) => sink.line(format!("{component}: pruned build archive from nix store")),
            Err(reason) => sink.line(format!("{component}: skipped nix store delete ({reason})")),
        }
    }

    fn resolve_podman(&self) -> Result<PathBuf, BuildFailure> {
        crate::runtime::preflight::resolve(&self.podman_bin).ok_or_else(|| BuildFailure {
            message: "podman is not installed; builds need Podman".to_string(),
        })
    }

    fn podman_exec(&self, args: &[&str], sink: Option<&LogSink>) -> Result<String, BuildFailure> {
        let podman = self.resolve_podman()?;
        let timeout = locate_timeout().map_err(|error| BuildFailure {
            message: error.to_string(),
        })?;
        let step = step_name(args);
        let mut command = self.podman_command(&podman, timeout, args);
        let mut child = command.spawn().map_err(|_| BuildFailure {
            message: format!("podman {step} failed to start"),
        })?;
        let Some(stdout_pipe) = child.stdout.take() else {
            return Err(BuildFailure {
                message: format!("podman {step} stdout unavailable"),
            });
        };
        let Some(stderr_pipe) = child.stderr.take() else {
            return Err(BuildFailure {
                message: format!("podman {step} stderr unavailable"),
            });
        };
        let sink_owned = sink.cloned();
        let stderr_reader = std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr_pipe);
            let mut buf = Vec::new();
            while let Ok(read) = reader.read_until(b'\n', &mut buf) {
                if read == 0 {
                    break;
                }
                if let Some(sink) = &sink_owned {
                    let line = normalize_log_line(&String::from_utf8_lossy(&buf));
                    if !line.is_empty() {
                        sink.line(line);
                    }
                }
                buf.clear();
            }
        });
        let mut stdout = Vec::new();
        let cap = u64::try_from(STDOUT_CAP.saturating_add(1)).unwrap_or(u64::MAX);
        let read = stdout_pipe.take(cap).read_to_end(&mut stdout);
        if read.is_err() || stdout.len() > STDOUT_CAP {
            kill_process_group(&mut child);
            let _ = child.wait();
            let _ = stderr_reader.join();
            return Err(BuildFailure {
                message: format!("podman {step} printed too much output"),
            });
        }
        let _ = stderr_reader.join();
        let status = child.wait().map_err(|_| BuildFailure {
            message: format!("podman {step} wait failed"),
        })?;
        let text = String::from_utf8_lossy(&stdout).into_owned();
        if let Some(sink) = sink {
            for line in text.lines() {
                let normalized = normalize_log_line(line);
                if !normalized.is_empty() {
                    sink.line(normalized);
                }
            }
        }
        let code = status.code().unwrap_or(-1);
        if !status.success() {
            if code == 124 || code == 137 {
                return Err(BuildFailure {
                    message: format!("podman {step} timed out"),
                });
            }
            return Err(BuildFailure {
                message: format!("podman {step} failed: exit {code}"),
            });
        }
        Ok(text)
    }

    fn podman_command(&self, podman: &Path, timeout: PathBuf, args: &[&str]) -> Command {
        let path_env = match podman.parent().and_then(Path::to_str) {
            Some(parent) if !parent.is_empty() && !BASE_PATH.split(':').any(|p| p == parent) => {
                format!("{parent}:{BASE_PATH}")
            }
            _ => BASE_PATH.to_string(),
        };
        let mut command = Command::new(timeout);
        command
            .arg("--signal=TERM")
            .arg("--kill-after=5")
            .arg(self.timeout.as_secs().to_string())
            .arg(podman)
            .args(args)
            .env_clear()
            .env("PATH", path_env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in [
            "HOME",
            "USER",
            "XDG_RUNTIME_DIR",
            "XDG_DATA_HOME",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        command
    }
}

fn step_name(args: &[&str]) -> &'static str {
    match args {
        ["load", ..] => "load",
        ["image", "inspect", ..] => "image inspect",
        ["tag", ..] => "tag",
        ["untag", ..] => "untag",
        _ => "command",
    }
}

fn parse_loaded(output: &str) -> Option<Loaded> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Loaded image:") {
            let value = rest.trim();
            if !value.is_empty() {
                return Some(Loaded::Named(value.to_string()));
            }
        }
        if let Some(rest) = trimmed.strip_prefix("Loaded image ID:") {
            let value = rest.trim();
            if !value.is_empty() {
                return Some(Loaded::Id(value.to_string()));
            }
        }
    }
    None
}

fn normalize_image_id(output: &str) -> Option<&str> {
    let trimmed = output.trim();
    let hex = trimmed.strip_prefix("sha256:").unwrap_or(trimmed);
    let valid = hex.len() == HEX_LEN
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    valid.then_some(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_loaded_distinguishes_named_and_id_only_archives() {
        assert_eq!(
            parse_loaded("Getting image source signatures\nLoaded image: localhost/app:latest\n"),
            Some(Loaded::Named("localhost/app:latest".to_string()))
        );
        let id = format!("sha256:{}", "b".repeat(64));
        assert_eq!(
            parse_loaded(&format!("Loaded image ID: {id}\n")),
            Some(Loaded::Id(id))
        );
        assert_eq!(parse_loaded("nothing loaded"), None);
    }

    #[test]
    fn normalize_image_id_accepts_bare_podman_hex_and_sha256_prefix() {
        let hex = "c".repeat(64);
        assert_eq!(normalize_image_id(&format!("{hex}\n")), Some(hex.as_str()));
        assert_eq!(
            normalize_image_id(&format!("sha256:{hex}\n")),
            Some(hex.as_str())
        );
        assert_eq!(normalize_image_id(&"C".repeat(64)), None);
        assert_eq!(normalize_image_id(&"c".repeat(63)), None);
    }
}
