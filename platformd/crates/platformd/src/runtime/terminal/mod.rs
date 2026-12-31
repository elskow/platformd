pub mod pty;
pub mod ws;

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{mpsc, oneshot};

pub use pty::WinSize;

const OUTPUT_CHANNEL_CAPACITY: usize = 64;
const INPUT_CHANNEL_CAPACITY: usize = 16;
const READ_BUFFER_BYTES: usize = 4096;
const DEFAULT_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Auto,
    Sh,
    Bash,
    Ash,
}

impl ShellKind {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None | Some("auto") => Ok(ShellKind::Auto),
            Some("sh") => Ok(ShellKind::Sh),
            Some("bash") => Ok(ShellKind::Bash),
            Some("ash") => Ok(ShellKind::Ash),
            Some(_) => Err("unsupported shell; choose auto, sh, bash, or ash".into()),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ShellKind::Auto => "auto",
            ShellKind::Sh => "sh",
            ShellKind::Bash => "bash",
            ShellKind::Ash => "ash",
        }
    }

    fn command_args(self) -> &'static [&'static str] {
        match self {
            ShellKind::Auto => &[
                "/bin/sh",
                "-c",
                "if command -v bash >/dev/null 2>&1; then exec bash -l; else exec sh; fi",
            ],
            ShellKind::Sh => &["/bin/sh"],
            ShellKind::Bash => &["/bin/bash"],
            ShellKind::Ash => &["/bin/ash"],
        }
    }
}

pub struct TerminalSession {
    master: Mutex<pty::PtyMaster>,
    input_tx: mpsc::Sender<Vec<u8>>,
    child: Arc<Mutex<Option<Child>>>,
    output_rx: mpsc::Receiver<Vec<u8>>,
    exit_rx: Option<oneshot::Receiver<Option<i32>>>,
}

impl std::fmt::Debug for TerminalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalSession").finish_non_exhaustive()
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn spawn_container_shell(
    podman_bin: &str,
    app: &platform_domain::Name,
    shell: ShellKind,
    size: WinSize,
) -> Result<TerminalSession, String> {
    let podman = crate::runtime::preflight::resolve(podman_bin)
        .ok_or_else(|| "podman is not installed; terminal requires Podman".to_string())?;
    let (master, slave) = pty::open_pty(size).map_err(|e| format!("failed to open PTY: {e}"))?;
    let mut reader =
        pty::try_clone_master(&master).map_err(|e| format!("failed to clone PTY reader: {e}"))?;
    let writer =
        pty::try_clone_master(&master).map_err(|e| format!("failed to clone PTY writer: {e}"))?;

    let mut command = build_exec_command(&podman, app, shell);
    let child = pty::spawn_in_pty(&mut command, slave)
        .map_err(|e| format!("failed to start podman exec: {e}"))?;
    let child = Arc::new(Mutex::new(Some(child)));
    let child_for_reader = Arc::clone(&child);

    let (output_tx, output_rx) = mpsc::channel(OUTPUT_CHANNEL_CAPACITY);
    let (input_tx, mut input_rx) = mpsc::channel::<Vec<u8>>(INPUT_CHANNEL_CAPACITY);
    let (exit_tx, exit_rx) = oneshot::channel();
    let reader_handle = std::thread::Builder::new()
        .name("platformd-pty-read".into())
        .spawn(move || {
            let mut buf = [0u8; READ_BUFFER_BYTES];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if output_tx.blocking_send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            drop(reader);
            let code = reap_child(&child_for_reader);
            let _ = exit_tx.send(code);
        })
        .map_err(|e| {
            kill_and_reap(&child);
            format!("failed to spawn PTY reader thread: {e}")
        })?;

    let writer_result = std::thread::Builder::new()
        .name("platformd-pty-write".into())
        .spawn(move || {
            let mut writer = writer;
            while let Some(chunk) = input_rx.blocking_recv() {
                if writer
                    .write_all(&chunk)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
            let _ = writer.flush();
        });
    if let Err(error) = writer_result {
        drop(output_rx);
        kill_and_reap(&child);
        let _ = reader_handle.join();
        return Err(format!("failed to spawn PTY writer thread: {error}"));
    }

    Ok(TerminalSession {
        master: Mutex::new(master),
        input_tx,
        child,
        output_rx,
        exit_rx: Some(exit_rx),
    })
}

fn request_kill(slot: &Arc<Mutex<Option<Child>>>) {
    if let Some(child) = slot.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        let _ = child.kill();
    }
}

fn kill_and_reap(slot: &Arc<Mutex<Option<Child>>>) {
    if let Some(mut child) = slot.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn build_exec_command(podman: &Path, app: &platform_domain::Name, shell: ShellKind) -> Command {
    let path_env = match podman.parent().and_then(Path::to_str) {
        Some(dir) if !dir.is_empty() => format!("{dir}:{DEFAULT_PATH}"),
        _ => DEFAULT_PATH.to_string(),
    };
    let mut command = Command::new(podman);
    command.env_clear().env("PATH", path_env);
    for key in [
        "HOME",
        "USER",
        "XDG_RUNTIME_DIR",
        "XDG_DATA_HOME",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    command
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .args([
            "exec",
            "-it",
            "-e",
            "TERM=xterm-256color",
            &format!("systemd-app-{app}"),
        ])
        .args(shell.command_args());
    command
}

fn reap_child(slot: &Arc<Mutex<Option<Child>>>) -> Option<i32> {
    let mut child = slot.lock().unwrap_or_else(PoisonError::into_inner).take()?;
    for _ in 0..10 {
        if let Ok(Some(status)) = child.try_wait() {
            return status.code();
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = child.kill();
    child.wait().ok().and_then(|status| status.code())
}

impl TerminalSession {
    pub async fn send_input(&self, data: &[u8]) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        self.input_tx
            .send(data.to_vec())
            .await
            .map_err(|_| "terminal input is closed".to_string())
    }

    pub fn resize(&self, size: WinSize) -> std::io::Result<()> {
        let master = self.master.lock().unwrap_or_else(PoisonError::into_inner);
        pty::set_winsize(&master, size)
    }

    pub fn output_rx(&mut self) -> &mut mpsc::Receiver<Vec<u8>> {
        &mut self.output_rx
    }

    pub fn take_exit_rx(&mut self) -> Option<oneshot::Receiver<Option<i32>>> {
        self.exit_rx.take()
    }

    pub fn shutdown(&self) {
        // Reaping belongs to the PTY reader thread; blocking an async task on
        // waitpid can stall the runtime, and the PTY must close to wake a child
        // blocked on terminal output.
        request_kill(&self.child);
    }
}
