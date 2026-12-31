use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::context::Api;
use platformd::reconcile::Reconcile;
use platformd::runtime::config::Config;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static SHUTDOWN: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_signal: i32) {
    SHUTDOWN.store(true, Ordering::SeqCst);
}

extern "C" {
    fn signal(signal: i32, handler: extern "C" fn(i32)) -> usize;
}

const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

#[derive(Default)]
struct CliFlags {
    dry_run: bool,
    daemon: bool,
    check: bool,
    config_path: Option<PathBuf>,
}

fn parse_flags(args: &[String]) -> Result<CliFlags, String> {
    let mut flags = CliFlags::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--dry-run" {
            flags.dry_run = true;
        } else if arg == "--daemon" {
            flags.daemon = true;
        } else if arg == "--check" {
            flags.check = true;
        } else if arg == "--config" {
            let Some(next) = args.next() else {
                return Err("--config requires a path".to_string());
            };
            if next.starts_with('-') {
                return Err(format!("--config requires a path, got {next:?}"));
            }
            flags.config_path = Some(PathBuf::from(next));
        } else if let Some(value) = arg.strip_prefix("--config=") {
            if value.is_empty() {
                return Err("--config= requires a non-empty path".to_string());
            }
            flags.config_path = Some(PathBuf::from(value));
        } else {
            return Err(format!("unknown flag {arg:?} (run with --help)"));
        }
    }
    Ok(flags)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "wait-ready") {
        std::process::exit(platformd::runtime::wait_ready::run(&args[1..]));
    }
    if args
        .first()
        .is_some_and(|arg| arg == "routes" || arg == "upgrade")
    {
        let config = if args[0] == "upgrade" {
            Config::default()
        } else {
            load_config_from(extract_config_path(&args)).0
        };
        let code = platformd::cli::run(&args, &config, &home()).unwrap_or_else(|| {
            eprintln!("platformd: usage: platformd routes adopt [--check] | upgrade [--check]");
            1
        });
        std::process::exit(code);
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("platformd {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let flags = match parse_flags(&args) {
        Ok(flags) => flags,
        Err(message) => {
            eprintln!("platformd: {message}");
            std::process::exit(2);
        }
    };

    if flags.check {
        std::process::exit(run_check());
    }

    let (config, config_path) = load_config_from(flags.config_path);

    if flags.daemon {
        run_daemon(&config, &config_path);
    } else {
        let reconcile = if flags.dry_run {
            Reconcile::dry_run(config, home())
        } else {
            Reconcile::new(config, home())
        };
        match reconcile.tick() {
            Ok(report) => println!("{report}"),
            Err(e) => fail(&e.to_string()),
        }
    }
}

fn run_check() -> i32 {
    let report = platformd::runtime::preflight::check_all();
    for check in &report.checks {
        let mark = if check.present {
            "ok"
        } else if check.need == platformd::runtime::preflight::Need::Optional {
            "missing (optional)"
        } else {
            "MISSING"
        };
        match &check.version {
            Some(version) => println!("{:<12} {mark:<19} {version}", check.name),
            None => println!("{:<12} {mark}", check.name),
        }
        if !check.present {
            println!("{:<12} → {}", "", check.remedy);
        }
    }
    let systemd_ok = match platformd::runtime::preflight::systemd_user_ready() {
        Ok(()) => {
            println!(
                "{:<12} ok                 user manager reachable",
                "systemd-user"
            );
            true
        }
        Err(e) => {
            println!("{:<12} MISSING            {e}", "systemd-user");
            false
        }
    };
    let podman_ok = match platformd::runtime::preflight::podman_can_run() {
        Ok(()) => {
            println!(
                "{:<12} ok                 rootless runtime ready",
                "podman-run"
            );
            true
        }
        Err(e) => {
            println!("{:<12} MISSING            {e}", "podman-run");
            false
        }
    };
    if let Ok(user) = std::env::var("USER") {
        if platformd::runtime::preflight::linger_enabled(&user) == Some(false) {
            println!(
                "linger       WARN               services stop when you log out; run: loginctl enable-linger {user}"
            );
        }
    }
    println!();
    println!("{}", report.summary());
    i32::from(!(report.is_healthy() && systemd_ok && podman_ok))
}

#[expect(
    clippy::too_many_lines,
    reason = "the daemon's start-up sequence: preflight, auth, the api thread, then the tick loop"
)]
fn run_daemon(config: &Config, config_path: &Path) {
    let dirs = platformd::runtime::Dirs::new(&home(), &config.paths);
    let preflight = platformd::runtime::preflight::check_daemon();
    if !preflight.report.is_healthy() {
        eprintln!("platformd: {}", preflight.report.summary());
        for check in preflight.report.blocking() {
            eprintln!("  {} - {}", check.name, check.remedy);
        }
        eprintln!("run `platformd --check` for the full report; refusing to start");
        std::process::exit(1);
    }
    if let Err(e) = preflight.systemd {
        eprintln!("platformd: {e}");
        eprintln!("  start a user systemd session, or run the daemon from a login shell");
        std::process::exit(1);
    }
    if let Err(e) = preflight.podman {
        eprintln!("platformd: {e}");
        eprintln!(
            "  check `podman info` as this user; rootless podman needs subuid/subgid mappings"
        );
        std::process::exit(1);
    }
    if let Err(e) = platformd::runtime::registry_auth::ensure_secure(&dirs.registry_auth) {
        eprintln!("platformd: {e}");
        eprintln!("  registry credentials must be owner-only; fix the file mode and restart");
        std::process::exit(1);
    }

    platformd::auth::init_proof_pool(config.policy.auth);

    // SAFETY: `signal` takes an `extern "C" fn(i32)` and the handler only stores
    // into a `static AtomicBool`, which is async-signal-safe. Registering these
    // before any thread is spawned keeps the handlers in place for the whole run.
    unsafe {
        signal(SIGINT, on_signal);
    }
    // SAFETY: same contract as the `SIGINT` registration above; `on_signal` writes
    // one `AtomicBool` and touches nothing else.
    unsafe {
        signal(SIGTERM, on_signal);
    }

    let shutdown = Arc::new(AtomicBool::new(false));
    let api_failed = Arc::new(AtomicBool::new(false));

    let state_dir = dirs.accounts.parent().unwrap_or(Path::new("."));
    if let Err(e) = ensure_dir(state_dir) {
        fail(&format!("cannot secure {}: {e}", state_dir.display()));
    }
    if let Err(e) = platformd::runtime::branding::write_nginx_branding_file(&dirs.home, config) {
        eprintln!("platformd: cannot publish branding pages: {e}");
    }

    let mut auth = AuthState::new(
        Accounts::load(&dirs.accounts).unwrap_or_else(|e| fail(&e.to_string())),
        Sessions::load(&dirs.sessions).unwrap_or_else(|e| fail(&e.to_string())),
    );
    auth.audit =
        platformd::auth::AuditLog::load(&dirs.audit).unwrap_or_else(|e| fail(&e.to_string()));
    auth.allow_registration = config.api.allow_registration;
    if let Some(ttl) = config.api.session_ttl_secs {
        auth.session_ttl_secs = ttl;
    }
    let pruned = auth.sessions.prune(platformd::unix_now());
    if pruned > 0 {
        let _ = auth.sessions.store(&dirs.sessions);
    }

    let api = Api::new_with_config_path(
        config.clone(),
        config_path.to_path_buf(),
        dirs.home.clone(),
        Arc::clone(&shutdown),
        auth,
    );
    let api_handle = Arc::new(api);
    let api_thread = {
        let api = Arc::clone(&api_handle);
        let failed = Arc::clone(&api_failed);
        std::thread::Builder::new()
            .name("platformd-http".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .max_blocking_threads(8)
                    .thread_keep_alive(std::time::Duration::from_secs(5))
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(e) => {
                        eprintln!("platformd api: cannot start tokio: {e}");
                        failed.store(true, Ordering::SeqCst);
                        SHUTDOWN.store(true, Ordering::SeqCst);
                        api.signal_shutdown();
                        return;
                    }
                };
                if let Err(e) = runtime.block_on(platformd::server::serve(Arc::clone(&api))) {
                    eprintln!("platformd api stopped: {e}");
                    if !SHUTDOWN.load(Ordering::SeqCst) {
                        failed.store(true, Ordering::SeqCst);
                        SHUTDOWN.store(true, Ordering::SeqCst);
                        api.signal_shutdown();
                    }
                }
            })
            .expect("spawn the http thread")
    };

    let reconcile = Reconcile::for_api(api_handle.as_ref());
    api_handle.daemon_active.store(true, Ordering::Release);
    let interval = std::time::Duration::from_secs(config.spec.poll_interval_secs.max(10));
    let history_path = dirs.history.clone();
    let mut last_requests = api_handle
        .history
        .read()
        .ok()
        .and_then(|h| h.latest())
        .map_or(0, |point| point.nginx_requests);
    let mut since_refresh = std::time::Duration::ZERO;
    let mut last_requests_seen = api_handle.reads();
    let mut tick_count: u64 = 0;

    while !SHUTDOWN.load(Ordering::SeqCst) {
        let (outcome, trace) = reconcile.tick_traced();
        api_handle.record_trace(trace);
        match outcome {
            Ok(report) => println!("{report}"),
            Err(e) => eprintln!("platformd tick failed: {e}"),
        }
        api_handle.notify_state();
        tick_count += 1;
        sample(
            api_handle.as_ref(),
            &history_path,
            &mut last_requests,
            if tick_count.is_multiple_of(5) {
                HistoryMode::Persist
            } else {
                HistoryMode::MemoryOnly
            },
        );
        sweep(api_handle.as_ref());
        let refresh = config.policy.refresh;
        let status_every = refresh.watched.get();
        let mut slept = std::time::Duration::ZERO;
        let mut since_status = std::time::Duration::ZERO;
        while slept < interval && !SHUTDOWN.load(Ordering::SeqCst) {
            let wait = interval
                .saturating_sub(slept)
                .min(status_every.saturating_sub(since_status))
                .min(std::time::Duration::from_secs(1))
                .max(std::time::Duration::from_millis(1));
            let started = std::time::Instant::now();
            if api_handle.wait_reconcile_or_timeout(wait) {
                break;
            }
            if SHUTDOWN.load(Ordering::SeqCst) {
                api_handle.signal_shutdown();
                break;
            }
            let elapsed = started.elapsed();
            slept += elapsed;
            since_status += elapsed;
            since_refresh += elapsed;
            if since_status >= status_every {
                since_status = std::time::Duration::ZERO;
                let seen = api_handle.reads();
                let activity = if seen == last_requests_seen {
                    platformd::runtime::policy::Activity::Idle
                } else {
                    platformd::runtime::policy::Activity::Watched
                };
                last_requests_seen = seen;
                if refresh.due(activity, since_refresh) == platformd::runtime::policy::Refresh::Skip
                {
                    continue;
                }
                since_refresh = std::time::Duration::ZERO;
                match reconcile.refresh_status() {
                    Ok(transitions) => {
                        let changed = !transitions.is_empty();
                        for transition in transitions {
                            println!(
                                "status: {} {} -> {} ({})",
                                transition.name,
                                transition.from.map_or(
                                    "absent",
                                    platformd::runtime::workloads::Lifecycle::as_str
                                ),
                                transition.to.map_or(
                                    "retired",
                                    platformd::runtime::workloads::Lifecycle::as_str
                                ),
                                transition.reason
                            );
                        }
                        if changed {
                            api_handle.notify_state();
                        }
                    }
                    Err(e) => eprintln!("platformd status refresh failed: {e}"),
                }
            }
        }
    }
    api_handle.daemon_active.store(false, Ordering::Release);
    if let Ok(history) = api_handle.history.read() {
        if let Err(e) = history.store(&history_path) {
            eprintln!("platformd: cannot store metrics history: {e}");
        }
    }
    api_handle.signal_shutdown();
    let _ = api_thread.join();
    if api_failed.load(Ordering::SeqCst) {
        std::process::exit(1);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryMode {
    Persist,
    MemoryOnly,
}

fn sample(api: &Api, history_path: &Path, last_requests: &mut u64, mode: HistoryMode) {
    let mut sample = platformd::runtime::metrics::read();
    sample.nginx = api.cached_nginx();
    let now = platformd::unix_now();
    let point = platformd::history::sample_point(&sample, *last_requests, now);
    if let Some(nginx) = sample.nginx {
        *last_requests = nginx.requests;
    }
    let snapshot = if let Ok(mut history) = api.history.write() {
        history.record(point);
        (mode == HistoryMode::Persist).then(|| history.clone())
    } else {
        None
    };
    if let Some(history) = snapshot {
        if let Err(e) = history.store(history_path) {
            eprintln!("platformd: cannot store metrics history: {e}");
        }
    }
}

fn sweep(api: &Api) {
    let now = platformd::unix_now();
    let (report, changed) = match api.auth.write() {
        Ok(mut auth) => {
            let report = auth.housekeeping(now);
            (report, report.changed())
        }
        Err(_) => return,
    };
    if changed {
        platformd::handler::auth::persist(api);
        println!(
            "housekeeping: {} sessions, {} tokens, {} login records dropped",
            report.sessions, report.csrf, report.attempts
        );
    }
}

fn ensure_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn extract_config_path(args: &[String]) -> Option<PathBuf> {
    for (index, arg) in args.iter().enumerate() {
        if arg == "--config" {
            return args.get(index + 1).map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            return (!value.is_empty()).then(|| PathBuf::from(value));
        }
    }
    None
}

fn load_config_from(configured: Option<PathBuf>) -> (Config, PathBuf) {
    let path = configured.unwrap_or_else(|| home().join(".config/platformd/config.toml"));
    (
        Config::load(&path).unwrap_or_else(|e| fail(&e.to_string())),
        path,
    )
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn print_help() {
    println!(
        "\
platformd - single-server application platform

Usage: platformd [OPTIONS]
       platformd routes adopt [--check]
       platformd upgrade [--check] [--version <tag>]

Options:
  --daemon          Run the reconciliation loop and web console server
  --dry-run         Validate apps.yaml and preview changes without applying them
  --check           Verify host prerequisites (podman, systemd-user, linger, nginx)
  routes adopt      Add a routes: entry for every app that relied on implicit routing
  --config <PATH>   Path to config.toml (default: ~/.config/platformd/config.toml)
  -h, --help        Show this help message
  -V, --version     Show version"
    );
}

fn fail(message: &str) -> ! {
    eprintln!("platformd: {message}");
    std::process::exit(1)
}
