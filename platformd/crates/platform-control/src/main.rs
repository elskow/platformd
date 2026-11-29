use platform_control::auth::{Accounts, AuthState, Sessions};
use platform_control::context::Api;
use platform_control::reconcile::Reconcile;
use platform_control::transport::{serve, Router};
use platform_runtime::config::Config;
use std::path::PathBuf;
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dry_run = args.iter().any(|arg| arg == "--dry-run");
    let daemon = args.iter().any(|arg| arg == "--daemon");

    let config_path = arg_value(&args, "--config")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config/platformd/config.toml"));

    if args.iter().any(|arg| arg == "--check") {
        let report = platform_runtime::preflight::check_all();
        for check in &report.checks {
            let mark = if check.present {
                "ok"
            } else if check.need == platform_runtime::preflight::Need::Optional {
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
        match platform_runtime::preflight::systemd_user_ready() {
            Ok(()) => println!(
                "{:<12} ok                 user manager reachable",
                "systemd-user"
            ),
            Err(e) => println!("{:<12} MISSING            {e}", "systemd-user"),
        }
        if let Ok(user) = std::env::var("USER") {
            if platform_runtime::preflight::linger_enabled(&user) == Some(false) {
                println!(
                    "linger       WARN               services stop when you log out; run: loginctl enable-linger {user}"
                );
            }
        }
        println!();
        println!("{}", report.summary());
        std::process::exit(if report.is_healthy() { 0 } else { 1 });
    }

    let config = match Config::load(&config_path) {
        Ok(config) => config,
        Err(e) => fail(&e.to_string()),
    };

    if daemon {
        run_daemon(config);
    } else {
        let reconcile = if dry_run {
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

fn run_daemon(config: Config) {
    let preflight = platform_runtime::preflight::check_all();
    if !preflight.is_healthy() {
        eprintln!("platformd: {}", preflight.summary());
        for check in preflight.blocking() {
            eprintln!("  {} — {}", check.name, check.remedy);
        }
        eprintln!("run `platformd --check` for the full report; refusing to start");
        std::process::exit(1);
    }
    if let Err(e) = platform_runtime::preflight::systemd_user_ready() {
        eprintln!("platformd: {e}");
        eprintln!("  start a user systemd session, or run the daemon from a login shell");
        std::process::exit(1);
    }
    if let Err(e) = platform_runtime::preflight::podman_can_run() {
        eprintln!("platformd: {e}");
        eprintln!(
            "  check `podman info` as this user; rootless podman needs subuid/subgid mappings"
        );
        std::process::exit(1);
    }
    if let Err(e) =
        platform_runtime::registry_auth::ensure_secure(&home().join(&config.paths.registry_auth))
    {
        eprintln!("platformd: {e}");
        eprintln!("  registry credentials must be owner-only; fix the file mode and restart");
        std::process::exit(1);
    }

    // SAFETY: the handler only stores to an AtomicBool, which is
    // async-signal-safe, and registration happens once before threads spawn.
    unsafe {
        signal(SIGINT, on_signal);
        signal(SIGTERM, on_signal);
    }

    let home = home();
    let shutdown = Arc::new(AtomicBool::new(false));

    let accounts_path = home.join(&config.paths.accounts);
    let audit_path = home.join(&config.paths.audit);
    let sessions_path = home.join(&config.paths.sessions);
    let mut auth = AuthState::new(
        Accounts::load(&accounts_path).unwrap_or_else(|e| fail(&e.to_string())),
        Sessions::load(&sessions_path).unwrap_or_else(|e| fail(&e.to_string())),
    );
    auth.audit = platform_control::auth::AuditLog::load(&audit_path)
        .unwrap_or_else(|e| fail(&e.to_string()));
    auth.allow_registration = config.api.allow_registration;
    if let Some(ttl) = config.api.session_ttl_secs {
        auth.session_ttl_secs = ttl;
    }
    let pruned = auth.sessions.prune(platform_control::unix_now());
    if pruned > 0 {
        let _ = auth.sessions.store(&sessions_path);
    }

    let api = Api::new(config.clone(), home.clone(), shutdown.clone(), auth);
    let api_handle = std::sync::Arc::new(api);
    {
        let api = api_handle.clone();
        let route: Router = platform_control::transport::router(platform_control::handler::route);
        std::thread::spawn(move || {
            if let Err(e) = serve(api, route) {
                eprintln!("platformd api stopped: {e}");
            }
        });
    }

    let reconcile = Reconcile::new(config.clone(), home.clone());
    let interval = std::time::Duration::from_secs(config.git.poll_interval_secs.max(10));
    let history_path = home.join(&config.paths.history);
    let mut history = platform_control::history::History::load(&history_path);
    let mut last_requests = history
        .latest()
        .map(|point| point.nginx_requests)
        .unwrap_or(0);

    while !SHUTDOWN.load(Ordering::SeqCst) {
        match reconcile.tick() {
            Ok(report) => println!("{report}"),
            Err(e) => eprintln!("platformd tick failed: {e}"),
        }
        sample(&config, &history_path, &mut history, &mut last_requests);
        sweep(api_handle.as_ref());
        let status_every = std::time::Duration::from_secs(config.paths.status_interval_secs.max(1));
        let mut slept = std::time::Duration::ZERO;
        let mut since_status = std::time::Duration::ZERO;
        while slept < interval && !SHUTDOWN.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(250));
            slept += std::time::Duration::from_millis(250);
            since_status += std::time::Duration::from_millis(250);
            if since_status >= status_every {
                since_status = std::time::Duration::ZERO;
                match reconcile.refresh_status() {
                    Ok(transitions) => {
                        for transition in transitions {
                            println!(
                                "status: {} {} -> {} ({})",
                                transition.name,
                                transition
                                    .from
                                    .map(|lifecycle| lifecycle.as_str())
                                    .unwrap_or("absent"),
                                transition
                                    .to
                                    .map(|lifecycle| lifecycle.as_str())
                                    .unwrap_or("retired"),
                                transition.reason
                            );
                        }
                    }
                    Err(e) => eprintln!("platformd status refresh failed: {e}"),
                }
            }
        }
    }
    shutdown.store(true, Ordering::SeqCst);
}

fn sample(
    config: &Config,
    history_path: &std::path::Path,
    history: &mut platform_control::history::History,
    last_requests: &mut u64,
) {
    let mut sample = platform_runtime::metrics::read();
    sample.nginx = platform_runtime::metrics::fetch_nginx_status(&config.paths.nginx_status);
    let now = platform_control::unix_now();
    let point = platform_control::history::sample_point(&sample, *last_requests, now);
    if let Some(nginx) = sample.nginx {
        *last_requests = nginx.requests;
    }
    history.record(point);
    if let Err(e) = history.store(history_path) {
        eprintln!("platformd: cannot store metrics history: {e}");
    }
}

fn sweep(api: &Api) {
    let now = platform_control::unix_now();
    let (report, changed) = match api.auth.lock() {
        Ok(mut auth) => {
            let report = auth.housekeeping(now);
            (report, report.changed())
        }
        Err(_) => return,
    };
    if changed {
        if let Ok(auth) = api.auth.lock() {
            platform_control::handler::auth::persist_locked(api, &auth);
        }
        println!(
            "housekeeping: {} sessions, {} tokens, {} login records dropped",
            report.sessions, report.csrf, report.attempts
        );
    }
}

fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn fail(message: &str) -> ! {
    eprintln!("platformd: {message}");
    std::process::exit(1)
}
