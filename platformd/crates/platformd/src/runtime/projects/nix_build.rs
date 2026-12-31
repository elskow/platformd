use platform_domain::RepoSlug;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::build::{normalize_log_line, LogSink};
use super::nix::{
    kill_process_group, locate_timeout, redact, reference, BuildLimits, CgroupMode, Nix, NixError,
    TempNixConf, CHILD_PATH,
};

const STDOUT_CAP: usize = 65_536;
const DELETE_TIMEOUT_SECS: u64 = 60;
const BUILD_SLICE: &str = "platformd-build.slice";

#[derive(Debug)]
pub struct BuiltArchive {
    path: PathBuf,
    gc_root: PathBuf,
}

impl BuiltArchive {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for BuiltArchive {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.gc_root);
    }
}

pub fn host_system() -> &'static str {
    match (std::env::consts::ARCH, std::env::consts::OS) {
        ("aarch64", "linux") => "aarch64-linux",
        ("x86_64", "macos") => "x86_64-darwin",
        ("aarch64", "macos") => "aarch64-darwin",
        _ => "x86_64-linux",
    }
}

pub fn expand_build_output_for(output: &str, system: &str) -> String {
    output
        .split('.')
        .map(|segment| {
            if segment == "{system}" {
                system
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

pub fn expand_build_output(output: &str) -> String {
    expand_build_output_for(output, host_system())
}

pub(super) fn build_args(
    flake_ref: &str,
    output: &str,
    out_link: &Path,
    limits: BuildLimits,
) -> Vec<String> {
    let expanded = expand_build_output(output);
    let ifd = if limits.allow_ifd { "true" } else { "false" };
    vec![
        "build".to_string(),
        "--out-link".to_string(),
        out_link.to_string_lossy().into_owned(),
        "--print-out-paths".to_string(),
        "--print-build-logs".to_string(),
        "--log-format".to_string(),
        "raw".to_string(),
        "--no-update-lock-file".to_string(),
        "--no-write-lock-file".to_string(),
        "--option".to_string(),
        "use-registries".to_string(),
        "false".to_string(),
        "--option".to_string(),
        "accept-flake-config".to_string(),
        "false".to_string(),
        "--option".to_string(),
        "allow-import-from-derivation".to_string(),
        ifd.to_string(),
        "--option".to_string(),
        "max-jobs".to_string(),
        limits.max_jobs.to_string(),
        "--option".to_string(),
        "cores".to_string(),
        limits.cores.to_string(),
        format!("{flake_ref}#{expanded}"),
    ]
}

impl Nix {
    #[expect(
        clippy::too_many_arguments,
        reason = "build inputs are distinct typed values passed directly from the builder"
    )]
    pub fn build(
        &self,
        repo: &RepoSlug,
        path: &str,
        commit: &str,
        output: &str,
        token: Option<&str>,
        out_link: &Path,
        sink: &LogSink,
    ) -> Result<BuiltArchive, NixError> {
        if let Some(parent) = out_link.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| NixError::BadBuildOutput(format!("gc root dir: {error}")))?;
        }
        let _ = std::fs::remove_file(out_link);

        let binary = self.locate_nix()?;
        let timeout = locate_timeout()?;
        let conf = TempNixConf::create(token)?;
        let flake_ref = reference(repo, path, commit);
        let args = build_args(&flake_ref, output, out_link, self.build_limits);

        let mut command = Command::new(timeout);
        command
            .arg("--signal=TERM")
            .arg("--kill-after=5")
            .arg(self.build_limits.timeout.as_secs().to_string())
            .env_clear()
            .env("PATH", CHILD_PATH)
            .env("NIX_USER_CONF_FILES", &conf.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in ["HOME", "USER"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        attach_build_command(&mut command, &binary, &args, self.build_limits);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }

        let mut child = command.spawn().map_err(|_| NixError::Unavailable {
            tool: "timeout".to_string(),
        })?;
        let Some(stdout_pipe) = child.stdout.take() else {
            let _ = std::fs::remove_file(out_link);
            return Err(NixError::BadBuildOutput("nix stdout is not piped".into()));
        };
        let Some(stderr_pipe) = child.stderr.take() else {
            let _ = std::fs::remove_file(out_link);
            return Err(NixError::BadBuildOutput("nix stderr is not piped".into()));
        };

        let sink_clone = sink.clone();
        let token_owned = token.map(str::to_string);
        let stderr_reader = std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr_pipe);
            let mut buf = Vec::new();
            while let Ok(read) = reader.read_until(b'\n', &mut buf) {
                if read == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&buf);
                let redacted = redact(&text, token_owned.as_deref());
                let line = normalize_log_line(&redacted);
                if !line.is_empty() {
                    sink_clone.line(line);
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
            let _ = std::fs::remove_file(out_link);
            if let Err(error) = read {
                return Err(NixError::BadBuildOutput(format!(
                    "cannot read nix output: {error}"
                )));
            }
            return Err(NixError::BadBuildOutput(
                "nix printed too much output".into(),
            ));
        }
        let _ = stderr_reader.join();
        let status = child.wait().map_err(|error| {
            let _ = std::fs::remove_file(out_link);
            NixError::BadBuildOutput(redact(&error.to_string(), token))
        })?;
        let code = status.code().unwrap_or(-1);
        if !status.success() {
            let _ = std::fs::remove_file(out_link);
            if code == 124 || code == 137 {
                return Err(NixError::BuildTimeout);
            }
            return Err(NixError::BuildFailed { code });
        }
        let out_text = String::from_utf8(stdout).map_err(|_| {
            let _ = std::fs::remove_file(out_link);
            NixError::BadBuildOutput("nix output was not valid UTF-8".into())
        })?;
        let archive_path = parse_archive_path(&out_text, out_link)?;
        Ok(BuiltArchive {
            path: archive_path,
            gc_root: out_link.to_path_buf(),
        })
    }

    pub fn delete_store_path(&self, path: &Path) -> Result<(), String> {
        let binary = self.locate_nix().map_err(|e| e.to_string())?;
        let timeout = locate_timeout().map_err(|e| e.to_string())?;
        let conf = TempNixConf::create(None).map_err(|e| e.to_string())?;
        let mut command = Command::new(timeout);
        command
            .arg("--signal=TERM")
            .arg("--kill-after=5")
            .arg(DELETE_TIMEOUT_SECS.to_string())
            .arg(binary)
            .arg("store")
            .arg("delete")
            .arg(path)
            .env_clear()
            .env("PATH", CHILD_PATH)
            .env("NIX_USER_CONF_FILES", &conf.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in ["HOME", "USER"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        let output = command
            .output()
            .map_err(|error| format!("cannot run nix store delete: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let first = stderr
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("exited non-zero");
        Err(normalize_log_line(first))
    }
}

fn attach_build_command(
    command: &mut Command,
    nix_bin: &Path,
    args: &[String],
    limits: BuildLimits,
) {
    if limits.cgroup == CgroupMode::SystemdUser && std::env::var_os("XDG_RUNTIME_DIR").is_some() {
        if let Some(systemd_run) = crate::runtime::preflight::resolve("systemd-run") {
            command
                .arg(systemd_run)
                .arg("--user")
                .arg("--scope")
                .arg("--quiet")
                .arg("--collect")
                .arg("-p")
                .arg(format!("Slice={BUILD_SLICE}"));
            if limits.mem_mib > 0 {
                let high = (u64::from(limits.mem_mib) * 85 / 100)
                    .max(64)
                    .min(u64::from(limits.mem_mib));
                command
                    .arg("-p")
                    .arg(format!("MemoryHigh={high}M"))
                    .arg("-p")
                    .arg(format!("MemoryMax={}M", limits.mem_mib));
            }
            if limits.cpu_percent > 0 {
                command
                    .arg("-p")
                    .arg(format!("CPUQuota={}%", limits.cpu_percent));
            }
            command.arg("--");
            for name in ["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
        }
    }
    command.arg(nix_bin).args(args);
}

fn parse_archive_path(out_text: &str, out_link: &Path) -> Result<PathBuf, NixError> {
    let lines: Vec<&str> = out_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let [single] = lines.as_slice() else {
        let _ = std::fs::remove_file(out_link);
        return Err(NixError::BadBuildOutput(format!(
            "expected one output path, got {}",
            lines.len()
        )));
    };
    let archive_path = PathBuf::from(single);
    if !archive_path.is_absolute() {
        let _ = std::fs::remove_file(out_link);
        return Err(NixError::BadBuildOutput(
            "output path is not absolute".into(),
        ));
    }
    if !archive_path.is_file() {
        let _ = std::fs::remove_file(out_link);
        return Err(NixError::BadBuildOutput(
            "output is not a single image archive file".into(),
        ));
    }
    Ok(archive_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn build_output_expands_system_placeholder_only() {
        assert_eq!(
            expand_build_output_for("packages.{system}.image", "aarch64-linux"),
            "packages.aarch64-linux.image"
        );
        assert_eq!(
            expand_build_output_for("packages.x86_64-linux.image", "aarch64-linux"),
            "packages.x86_64-linux.image"
        );
    }

    #[test]
    fn build_args_include_streaming_and_resource_limit_flags() {
        let limits = BuildLimits {
            timeout: Duration::from_secs(60),
            max_jobs: 1,
            cores: 2,
            mem_mib: 1024,
            cpu_percent: 150,
            allow_ifd: false,
            cgroup: CgroupMode::Disabled,
        };
        let args = build_args(
            "github:acme/repo/0123456789abcdef0123456789abcdef01234567",
            "packages.{system}.image",
            Path::new("/tmp/gc-root"),
            limits,
        );
        for flag in [
            "--out-link",
            "/tmp/gc-root",
            "--print-out-paths",
            "--print-build-logs",
            "--log-format",
            "raw",
            "max-jobs",
            "1",
            "cores",
            "2",
            "allow-import-from-derivation",
            "false",
        ] {
            assert!(args.contains(&flag.to_string()), "missing {flag}: {args:?}");
        }
        assert!(args
            .last()
            .is_some_and(|last| last.ends_with(&format!("#packages.{}.image", host_system()))));
    }
}
