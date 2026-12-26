use platform_domain::Route;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const LIVE: &str = "active";
pub const STAGING: &str = "candidate";
pub const PREVIOUS: &str = "previous";
pub const RELEASES: &str = "releases";
const RELOAD_TIMEOUT: Duration = Duration::from_secs(15);

static NEXT_SERIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn at(root: &Path) -> Self {
        Layout {
            root: root.to_path_buf(),
        }
    }

    pub fn live(&self) -> PathBuf {
        self.root.join(LIVE)
    }

    pub fn staging(&self) -> PathBuf {
        self.root.join(STAGING)
    }

    pub fn previous(&self) -> PathBuf {
        self.root.join(PREVIOUS)
    }

    pub fn releases(&self) -> PathBuf {
        self.root.join(RELEASES)
    }
}

#[derive(Debug)]
pub struct Publication<'a> {
    pub layout: &'a Layout,
    pub routes: &'a [Route],
    pub config: String,
    pub bootstrap: String,
    pub default_server: String,
    pub waking_page: Option<(&'a std::path::Path, &'a str)>,
    pub not_found_page: Option<(&'a std::path::Path, &'a str)>,
    pub server_error_page: Option<(&'a std::path::Path, &'a str)>,
    pub validate: bool,
}

pub fn publish(publication: &Publication<'_>) -> Result<PathBuf, String> {
    super::validate_directive_path(&publication.layout.root)?;
    for page in [
        publication.waking_page,
        publication.not_found_page,
        publication.server_error_page,
    ]
    .into_iter()
    .flatten()
    {
        super::validate_directive_path(page.0)?;
    }
    stage(publication)?;
    if publication.validate {
        validate(publication.layout)?;
    }
    install_static_pages(publication)?;
    promote(publication.layout)?;
    if publication.validate {
        if let Err(e) = reload() {
            return match rollback(publication.layout) {
                Ok(()) => Err(format!("reload failed and was rolled back: {e}")),
                Err(rb_err) => Err(format!(
                    "reload failed ({e}) and rollback failed ({rb_err})"
                )),
            };
        }
    }
    Ok(publication.layout.live())
}

fn nginx_binary() -> std::path::PathBuf {
    for candidate in ["/usr/sbin/nginx", "/sbin/nginx", "/usr/bin/nginx"] {
        let path = std::path::Path::new(candidate);
        if path.is_file() {
            return path.to_path_buf();
        }
    }
    std::path::PathBuf::from("nginx")
}

fn systemctl_binary() -> std::path::PathBuf {
    for candidate in ["/usr/bin/systemctl", "/bin/systemctl"] {
        let path = std::path::Path::new(candidate);
        if path.is_file() {
            return path.to_path_buf();
        }
    }
    std::path::PathBuf::from("systemctl")
}

pub fn write_atomic(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{}: no parent directory", path.display()))?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let name = path
        .file_name()
        .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().into_owned());
    let serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{name}.tmp-{}-{serial}", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("{}: {e}", tmp.display()))?;
    if let Err(err) = file
        .write_all(contents.as_ref())
        .and_then(|()| file.sync_all())
    {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {err}", tmp.display()));
    }
    drop(file);
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {err}", path.display()));
    }
    Ok(())
}

fn install_static_pages(publication: &Publication<'_>) -> Result<(), String> {
    if let Some((root, page)) = publication.waking_page {
        write_atomic(&root.join("index.html"), page)?;
    }
    if let Some((root, page)) = publication.not_found_page {
        write_atomic(&root.join("404.html"), page)?;
    }
    if let Some((root, page)) = publication.server_error_page {
        write_atomic(&root.join("500.html"), page)?;
    }
    Ok(())
}

fn stage(publication: &Publication<'_>) -> Result<(), String> {
    let staging = publication.layout.staging();
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    }
    std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;

    write(&staging.join("routes.conf"), &publication.config)?;
    write(
        &staging.join("routes.tbl"),
        render_table(publication.routes),
    )?;
    write(&staging.join("bootstrap.conf"), &publication.bootstrap)?;
    write(&staging.join("default.conf"), &publication.default_server)
}

fn write(path: &std::path::Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(path, contents).map_err(|e| format!("{}: {e}", path.display()))
}

fn render_table(routes: &[Route]) -> String {
    use std::fmt::Write;

    routes.iter().fold(String::new(), |mut table, route| {
        let _ = writeln!(table, "{} {}", route.name, route.port.get());
        table
    })
}

fn validate(layout: &Layout) -> Result<(), String> {
    let probe = layout.root.join("probe.conf");
    let probe_pid = layout.root.join("probe.pid");
    let contents = format!(
        "events {{}}\nhttp {{\n  include {staging}/routes.conf;\n  include {staging}/bootstrap.conf;\n  include {staging}/default.conf;\n}}\n",
        staging = layout.staging().display()
    );
    write(&probe, contents)?;
    let global = format!("pid {}; error_log stderr;", probe_pid.display());
    let result = Command::new(nginx_binary())
        .arg("-t")
        .arg("-g")
        .arg(&global)
        .arg("-c")
        .arg(&probe)
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                "nginx is not installed; cannot validate routes".to_string()
            }
            _ => e.to_string(),
        });
    let _ = std::fs::remove_file(&probe);
    let _ = std::fs::remove_file(&probe_pid);

    match result? {
        output if output.status.success() => Ok(()),
        output => Err(format!(
            "nginx rejected the candidate: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

fn replace_symlink(link: &Path, target: &Path) -> Result<(), String> {
    let serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
    let parent = link
        .parent()
        .ok_or_else(|| format!("{}: no parent directory", link.display()))?;
    let name = link
        .file_name()
        .map_or_else(|| "link".to_string(), |n| n.to_string_lossy().into_owned());
    let next = parent.join(format!(".{name}.next-{}-{serial}", std::process::id()));
    let _ = std::fs::remove_file(&next);
    std::os::unix::fs::symlink(target, &next)
        .map_err(|e| format!("symlink {}: {e}", next.display()))?;
    if let Err(err) = std::fs::rename(&next, link) {
        let _ = std::fs::remove_file(&next);
        return Err(format!(
            "rename {} -> {}: {err}",
            next.display(),
            link.display()
        ));
    }
    Ok(())
}

fn current_release_target(link: &Path) -> Option<PathBuf> {
    std::fs::read_link(link).ok()
}

fn promote(layout: &Layout) -> Result<(), String> {
    let releases = layout.releases();
    std::fs::create_dir_all(&releases).map_err(|e| format!("{}: {e}", releases.display()))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
    let release_name = format!("{ts}-{}-{serial}", std::process::id());
    let release_dir = releases.join(&release_name);
    let relative_target = PathBuf::from(RELEASES).join(&release_name);

    std::fs::rename(layout.staging(), &release_dir).map_err(|e| {
        format!(
            "{} -> {}: {e}",
            layout.staging().display(),
            release_dir.display()
        )
    })?;

    let live = layout.live();
    let prev_target = match std::fs::symlink_metadata(&live) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::read_link(&live).ok(),
        Ok(meta) if meta.file_type().is_dir() => {
            let migrated_name = format!("migrated-{}-{serial}", std::process::id());
            let migrated_dir = releases.join(&migrated_name);
            std::fs::rename(&live, &migrated_dir).map_err(|e| {
                format!(
                    "migrate {} -> {}: {e}",
                    live.display(),
                    migrated_dir.display()
                )
            })?;
            Some(PathBuf::from(RELEASES).join(&migrated_name))
        }
        Ok(_) => {
            return Err(format!(
                "{} exists and is not a symlink or directory",
                live.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", live.display())),
    };

    replace_symlink(&live, &relative_target)?;

    let previous = layout.previous();
    if let Some(target) = prev_target {
        if matches!(
            std::fs::symlink_metadata(&previous),
            Ok(meta) if meta.file_type().is_dir() && !meta.file_type().is_symlink()
        ) {
            std::fs::remove_dir_all(&previous)
                .map_err(|e| format!("{}: {e}", previous.display()))?;
        }
        replace_symlink(&previous, &target)?;
    }

    prune_old_releases(layout);
    Ok(())
}

fn prune_old_releases(layout: &Layout) {
    let keep_live = current_release_target(&layout.live());
    let keep_prev = current_release_target(&layout.previous());
    let Ok(entries) = std::fs::read_dir(layout.releases()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let rel = PathBuf::from(RELEASES).join(&name);
        if keep_live.as_ref() == Some(&rel) || keep_prev.as_ref() == Some(&rel) {
            continue;
        }
        let _ = std::fs::remove_dir_all(entry.path());
    }
}

fn rollback(layout: &Layout) -> Result<(), String> {
    let previous = layout.previous();
    let target = std::fs::read_link(&previous)
        .map_err(|e| format!("no previous release symlink at {}: {e}", previous.display()))?;
    replace_symlink(&layout.live(), &target)?;
    reload()
}

pub fn reload() -> Result<(), String> {
    let mut command = Command::new(systemctl_binary());
    command.args(["reload", "nginx"]);
    run_with_timeout(&mut command, RELOAD_TIMEOUT)
}

fn run_with_timeout(command: &mut Command, timeout: Duration) -> Result<(), String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => {
                return Err(format!("systemctl reload nginx exited with {status}"));
            }
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "systemctl reload nginx timed out after {}s",
                    timeout.as_secs()
                ));
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}
