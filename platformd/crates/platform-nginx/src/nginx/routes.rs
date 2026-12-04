use platform_domain::Route;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const LIVE: &str = "active";
pub const STAGING: &str = "candidate";
pub const PREVIOUS: &str = "previous";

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
    stage(publication)?;
    if publication.validate {
        validate(publication.layout)?;
    }
    promote(publication.layout)?;
    if publication.validate {
        if let Err(e) = reload() {
            rollback(publication.layout);
            return Err(format!("reload failed and was rolled back: {e}"));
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

fn install_static_page(target: &std::path::Path, name: &str, page: &str) -> Result<(), String> {
    std::fs::create_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let staged = target.join(format!(".{name}.new"));
    std::fs::write(&staged, page).map_err(|e| format!("{}: {e}", staged.display()))?;
    std::fs::rename(&staged, target.join(name))
        .map_err(|e| format!("{}: {e}", target.join(name).display()))
}

fn stage(publication: &Publication<'_>) -> Result<(), String> {
    if let Some((root, page)) = publication.waking_page {
        install_static_page(root, "index.html", page)?;
    }
    if let Some((root, page)) = publication.not_found_page {
        install_static_page(root, "404.html", page)?;
    }
    if let Some((root, page)) = publication.server_error_page {
        install_static_page(root, "500.html", page)?;
    }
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
    let contents = format!(
        "events {{}}\nhttp {{\n  include {staging}/routes.conf;\n  include {staging}/bootstrap.conf;\n  include {staging}/default.conf;\n}}\n",
        staging = layout.staging().display()
    );
    write(&probe, contents)?;
    let result = Command::new(nginx_binary())
        .arg("-t")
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

    match result? {
        output if output.status.success() => Ok(()),
        output => Err(format!(
            "nginx rejected the candidate: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

fn promote(layout: &Layout) -> Result<(), String> {
    if layout.previous().exists() {
        std::fs::remove_dir_all(layout.previous())
            .map_err(|e| format!("{}: {e}", layout.previous().display()))?;
    }
    if layout.live().exists() {
        std::fs::rename(layout.live(), layout.previous())
            .map_err(|e| format!("{}: {e}", layout.live().display()))?;
    }
    std::fs::rename(layout.staging(), layout.live())
        .map_err(|e| format!("{}: {e}", layout.staging().display()))
}

fn rollback(layout: &Layout) {
    let _ = std::fs::remove_dir_all(layout.live());
    if layout.previous().exists() && std::fs::rename(layout.previous(), layout.live()).is_ok() {
        let _ = reload();
    }
}

pub fn reload() -> Result<(), String> {
    run(Command::new("systemctl").args(["reload", "nginx"]))
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
}
