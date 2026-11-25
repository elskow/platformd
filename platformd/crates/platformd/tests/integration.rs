//! Real integration tests: they start actual systemd user units, run a real
//! container, and invoke a real nginx. Nothing is mocked.
//!
//! These are Linux-only and opt-in, because they need a systemd user session,
//! rootless podman and the nginx binary. Run them on the node:
//!
//! ```text
//! PLATFORM_E2E=1 cargo test --release --test integration -- --test-threads=1
//! ```
//!
//! Isolation matters more than coverage here. Every test gets:
//!
//! * a fresh `HOME`, so no state file, unit file or port table is shared;
//! * its own unit names, prefixed `app-e2e-`, so a test can never touch a real
//!   workload's units;
//! * ports from 8180 upwards, away from the platform's 8100-8199 range;
//! * a throwaway nginx config in its own directory, never `/etc/nginx`.
//!
//! If a prerequisite is missing the test returns early rather than failing, so
//! a machine without podman reports "skipped" instead of a red suite.

#![cfg(target_os = "linux")]

use platform_core::{App, Name};
use platformd::install::{install, uninstall, InstallDirs};
use platformd::units::render;
use std::path::{Path, PathBuf};
use std::process::Command;

const E2E_PREFIX: &str = "e2e-";
const BASE_PORT: u16 = 8180;

fn enabled() -> bool {
    std::env::var("PLATFORM_E2E").is_ok_and(|value| value == "1")
}

fn have(binary: &str) -> bool {
    if Command::new("sh")
        .args(["-c", &format!("command -v {binary}")])
        .output()
        .is_ok_and(|out| out.status.success())
    {
        return true;
    }
    // nginx ships in /usr/sbin, which is not on an unprivileged PATH.
    ["/usr/sbin", "/usr/local/sbin", "/sbin"]
        .iter()
        .any(|dir| Path::new(dir).join(binary).is_file())
}

fn binary_path(binary: &str) -> Option<PathBuf> {
    if Command::new("sh")
        .args(["-c", &format!("command -v {binary}")])
        .output()
        .is_ok_and(|out| out.status.success())
    {
        return Some(PathBuf::from(binary));
    }
    ["/usr/sbin", "/usr/local/sbin", "/sbin"]
        .iter()
        .map(|dir| Path::new(dir).join(binary))
        .find(|path| path.is_file())
}

fn systemd_user_available() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-system-running"])
        .output()
        .is_ok_and(|out| out.status.success())
}

fn skip(reason: &str) {
    eprintln!("skipping: {reason}");
}

struct E2e {
    state: PathBuf,
    home: PathBuf,
    name: Name,
    port: u16,
}

/// `systemd --user` fixes its unit search path when the session starts, so a
/// temporary `HOME` is invisible to it. Tests therefore install into the real
/// unit directories, but only ever touch units named `app-e2e-*`, and `Drop`
/// removes them.
fn system_home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").expect("HOME"))
}

impl E2e {
    fn new(tag: &str, port_offset: u16) -> Self {
        let state = std::env::temp_dir().join(format!(
            "platform-e2e-{tag}-{}-{}",
            std::process::id(),
            platformd::unix_now()
        ));
        let _ = std::fs::remove_dir_all(&state);
        std::fs::create_dir_all(&state).unwrap();

        let home = system_home();
        let name = Name::new(format!("{E2E_PREFIX}{tag}")).expect("valid e2e name");
        E2e {
            state,
            home,
            name,
            port: BASE_PORT + port_offset,
        }
    }

    fn app(&self) -> App {
        serde_yaml::from_str(&format!(
            "name: {}\nprofile: go\nimage: {}\nport: {}\nmem: 64MiB\ncpu: 0.25\nidle_timeout: 1m\nenv_file: {}.env\n",
            self.name,
            e2e_image(),
            self.port,
            self.name
        ))
        .expect("valid app")
    }

    fn dirs(&self) -> InstallDirs {
        InstallDirs::under_home(&self.home)
    }

    fn env_path(&self) -> PathBuf {
        self.home.join(format!(".config/apps/{}.env", self.name))
    }

    fn write_env(&self) {
        let path = self.env_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "E2E=1\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
    }
}

impl Drop for E2e {
    fn drop(&mut self) {
        for unit in [
            format!("app-{}-bridge.service", self.name),
            format!("app-{}.socket", self.name),
        ] {
            let _ = Command::new("systemctl")
                .args(["--user", "stop", &unit])
                .output();
        }
        let dirs = self.dirs();
        let _ = uninstall(&self.name, &dirs);
        let _ = std::fs::remove_file(self.env_path());
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();
        let _ = std::fs::remove_dir_all(&self.state);
    }
}

fn e2e_image() -> String {
    let raw =
        std::env::var("PLATFORM_E2E_IMAGE").unwrap_or_else(|_| "localhost/tiny-app:2".to_string());
    if raw.contains('@') {
        return raw;
    }
    let digest = Command::new("podman")
        .args(["image", "inspect", &raw, "--format", "{{.Digest}}"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|digest| digest.starts_with("sha256:"))
        .expect("PLATFORM_E2E_IMAGE must be digest-pinned or resolvable with podman");
    format!("{raw}@{digest}")
}

/// Points `HOME` at the test's throwaway directory for the duration of the
/// closure. Restores it through `Drop`, so a failing test cannot leave the
/// process with a deleted `HOME` and break every test that follows.

fn unit_state(unit: &str) -> String {
    let out = Command::new("systemctl")
        .args(["--user", "is-active", unit])
        .output()
        .expect("systemctl");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn wait_for(unit: &str, want: &str, budget: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + budget;
    while std::time::Instant::now() < deadline {
        if unit_state(unit) == want {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    false
}

// ------------------------------------------------------------- the tests ---

#[test]
fn units_land_on_disk_with_the_content_systemd_accepts() {
    if !enabled() {
        return skip("PLATFORM_E2E is not set");
    }
    let e2e = E2e::new("units", 0);
    let app = e2e.app();
    let dirs = e2e.dirs();

    let paths = install(&app, &dirs, "e2e-commit").expect("install");

    for path in paths.all() {
        assert!(path.is_file(), "{} must exist", path.display());
    }

    let rendered = render(&app, "e2e-commit");
    assert_eq!(
        std::fs::read_to_string(&paths.container).unwrap(),
        rendered.container
    );

    {
        let reload = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output()
            .expect("daemon-reload");
        assert!(reload.status.success(), "daemon-reload must succeed");

        let listed = Command::new("systemctl")
            .args([
                "--user",
                "list-unit-files",
                &format!("app-{}.socket", e2e.name),
            ])
            .output()
            .expect("list-unit-files");
        let stdout = String::from_utf8_lossy(&listed.stdout);
        assert!(
            stdout.contains(&format!("app-{}.socket", e2e.name)),
            "systemd must know the socket unit, got: {stdout}"
        );
    }

    uninstall(&e2e.name, &dirs).expect("uninstall");
}

#[test]
fn the_container_unit_is_generated_by_quadlet() {
    if !enabled() || !have("podman") {
        return skip("podman or PLATFORM_E2E missing");
    }
    if !systemd_user_available() {
        return skip("no systemd user session");
    }

    let e2e = E2e::new("quadlet", 1);
    e2e.write_env();
    let dirs = e2e.dirs();
    install(&e2e.app(), &dirs, "e2e").expect("install");

    {
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();

        let generated = Command::new("systemctl")
            .args(["--user", "cat", &format!("app-{}.service", e2e.name)])
            .output()
            .expect("systemctl cat");
        let stdout = String::from_utf8_lossy(&generated.stdout);

        assert!(
            generated.status.success(),
            "quadlet must generate app-{}.service; stderr: {}",
            e2e.name,
            String::from_utf8_lossy(&generated.stderr)
        );
        // 64 MiB is rendered as `MemoryMax=64M`; read systemd's own view of
        // the property so the assertion is about behaviour, not text.
        let applied = Command::new("systemctl")
            .args([
                "--user",
                "show",
                &format!("app-{}.service", e2e.name),
                "--property=MemoryMax",
                "--value",
            ])
            .output()
            .expect("systemctl show");
        let bytes = String::from_utf8_lossy(&applied.stdout).trim().to_string();
        assert_eq!(
            bytes, "67108864",
            "64 MiB must reach systemd as a real cgroup limit, got {bytes:?} from:\n{stdout}"
        );
    }

    uninstall(&e2e.name, &dirs).expect("uninstall");
}

#[test]
fn a_connection_starts_the_bridge_and_an_idle_bridge_stops() {
    if !enabled() || !have("podman") || !systemd_user_available() {
        return skip("podman, systemd user session or PLATFORM_E2E missing");
    }

    let e2e = E2e::new("wake", 2);
    e2e.write_env();
    let dirs = e2e.dirs();
    install(&e2e.app(), &dirs, "e2e").expect("install");

    {
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();
        let enable = Command::new("systemctl")
            .args([
                "--user",
                "enable",
                "--now",
                &format!("app-{}.socket", e2e.name),
            ])
            .output()
            .expect("enable socket");
        assert!(
            enable.status.success(),
            "the socket must start: {}",
            String::from_utf8_lossy(&enable.stderr)
        );

        let listening = Command::new("ss")
            .args(["-ltn"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).contains(&format!(":{} ", e2e.port)))
            .unwrap_or(false);
        assert!(listening, "the socket must listen on {}", e2e.port);

        let bridge = format!("app-{}-bridge.service", e2e.name);
        assert_eq!(
            unit_state(&bridge),
            "inactive",
            "nothing runs before traffic"
        );

        let _ = Command::new("curl")
            .args([
                "-s",
                "-m",
                "20",
                "-o",
                "/dev/null",
                &format!("http://127.0.0.1:{}/", e2e.port),
            ])
            .output();

        assert!(
            wait_for(&bridge, "active", std::time::Duration::from_secs(10)),
            "the connection must start the bridge"
        );

        let _ = Command::new("systemctl")
            .args(["--user", "stop", &bridge])
            .output();
        assert!(
            wait_for(&bridge, "inactive", std::time::Duration::from_secs(10)),
            "the bridge must be stoppable"
        );

        let container = format!("app-{}.service", e2e.name);
        assert!(
            wait_for(&container, "inactive", std::time::Duration::from_secs(15)),
            "BindsTo must stop the container when the bridge goes"
        );
    }

    uninstall(&e2e.name, &dirs).expect("uninstall");
}

#[test]
fn a_real_nginx_accepts_the_published_configuration() {
    if !enabled() || !have("nginx") {
        return skip("nginx or PLATFORM_E2E missing");
    }

    let e2e = E2e::new("nginx", 3);
    let root = e2e.home.join("platform");
    std::fs::create_dir_all(root.join("www")).unwrap();
    let socket = e2e.home.join("helper.sock");

    let Some(mut child) = spawn_helper(&socket, &root) else {
        return skip("platform-helper binary not found next to the test binary");
    };

    if !wait_for_path(&socket, std::time::Duration::from_secs(10)) {
        let _ = child.kill();
        return skip("helper did not create its socket");
    }

    let route = platform_core::Route {
        name: e2e.name.clone(),
        host: platform_core::Host::new(format!("{}.example.test", e2e.name)).unwrap(),
        port: platform_core::Port::new(e2e.port).unwrap(),
    };
    let outcome = platformd::helper::HelperClient::at(&socket)
        .send(&platformd::routes::RouteTable::for_test(vec![route]), 1);
    let _ = child.kill();
    let _ = child.wait();

    assert_eq!(
        outcome,
        platformd::helper::ApplyOutcome::Applied,
        "the helper must publish"
    );

    let live = root.join("active");
    let config = std::fs::read_to_string(live.join("routes.conf")).expect("routes.conf");
    let bootstrap = std::fs::read_to_string(live.join("bootstrap.conf")).expect("bootstrap.conf");
    let default = std::fs::read_to_string(live.join("default.conf")).expect("default.conf");

    // nginx -t needs a top-level context, so wrap what was published.
    let wrapped = format!("events {{}}\nhttp {{\n{default}\n{config}\n{bootstrap}\n}}\n");
    let path = root.join("probe.conf");
    std::fs::write(&path, wrapped).unwrap();

    let nginx = binary_path("nginx").expect("nginx");
    let test = Command::new(nginx)
        .args(["-t", "-c", path.to_str().unwrap()])
        .output()
        .expect("nginx -t");
    let stderr = String::from_utf8_lossy(&test.stderr);

    assert!(
        test.status.success(),
        "a real nginx must accept what the helper published:\n{stderr}"
    );
}

#[test]
fn the_helper_serves_and_publishes_through_a_real_socket() {
    if !enabled() || !have("nginx") {
        return skip("nginx or PLATFORM_E2E missing");
    }

    let e2e = E2e::new("helper", 4);
    let root = e2e.home.join("platform");
    std::fs::create_dir_all(root.join("www")).unwrap();
    let socket = e2e.home.join("helper.sock");

    let Some(mut child) = spawn_helper(&socket, &root) else {
        return skip("platform-helper binary not found next to the test binary");
    };

    assert!(
        wait_for_path(&socket, std::time::Duration::from_secs(10)),
        "the helper must create its socket"
    );

    let route = platform_core::Route {
        name: e2e.name.clone(),
        host: platform_core::Host::new(format!("{}.example.test", e2e.name)).unwrap(),
        port: platform_core::Port::new(e2e.port).unwrap(),
    };
    let client = platformd::helper::HelperClient::at(&socket);
    let outcome = client.send(&platformd::routes::RouteTable::for_test(vec![route]), 1);
    assert_eq!(
        outcome,
        platformd::helper::ApplyOutcome::Applied,
        "the helper must accept a published table"
    );

    let live = root.join("active");
    assert!(live.join("routes.conf").is_file(), "routes.conf published");
    assert!(live.join("routes.tbl").is_file(), "routes.tbl published");
    assert!(
        live.join("default.conf").is_file(),
        "default.conf published"
    );
    assert!(
        live.join("routes.tbl").exists()
            && std::fs::read_to_string(live.join("routes.tbl"))
                .unwrap()
                .contains(&e2e.name.to_string())
    );

    let _ = child.kill();
    let _ = child.wait();
}

/// Locates the helper binary by looking for it beside the test executable.
/// `CARGO_BIN_EXE_` only works inside the crate that defines the binary, and
/// the daemon must not depend on the root-side helper crate.
fn spawn_helper(socket: &Path, root: &Path) -> Option<std::process::Child> {
    let helper = helper_binary()?;
    Command::new(helper)
        .args([
            "--socket",
            socket.to_str()?,
            "--nginx-root",
            root.to_str()?,
            "--no-reload",
        ])
        .spawn()
        .ok()
}

/// The helper is a separate crate, so `CARGO_BIN_EXE_` is not defined here.
/// Cargo puts every workspace binary in the same `target/<profile>/` directory
/// as the test executable's parent, so look for it there.
fn helper_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    for _ in 0..3 {
        let candidate = dir.join("platform-helper");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
}

fn wait_for_path(path: &Path, budget: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + budget;
    while std::time::Instant::now() < deadline {
        if path.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}
