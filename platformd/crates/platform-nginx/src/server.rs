use crate::nginx::{self, CertOutcome, IssuePolicy};
use crate::protocol::{self, IngressMode, Options, TlsMode};
use crate::security;
use platform_domain::Route;
use platform_hpl::{Request, Response};
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MAX_REQUEST_BYTES: usize = 32 * 1024;
const GENERATION_FILE: &str = "generation.txt";
const CERTBOT_RETRY_SECS: u64 = 60;
const RENEWAL_CHECK_SECS: u64 = 6 * 60 * 60;

struct Shared {
    options: Options,
    publish_lock: Mutex<()>,
    state: Mutex<WorkerState>,
    wake: Condvar,
}

#[derive(Clone)]
struct ApplySnapshot {
    generation: u64,
    routes: Vec<Route>,
    options: Options,
    certs: BTreeMap<String, CertOutcome>,
}

struct WorkerState {
    latest: Option<ApplySnapshot>,
    backoff_until: BTreeMap<String, Instant>,
    last_renewal: Instant,
}

impl WorkerState {
    fn new() -> Self {
        WorkerState {
            latest: None,
            backoff_until: BTreeMap::new(),
            last_renewal: Instant::now(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn serve(options: &Options) -> Result<(), String> {
    let listener = protocol::bind(&options.socket)?;
    let expected_uid = security::expected_uid()?;
    let shared = Arc::new(Shared {
        options: options.clone(),
        publish_lock: Mutex::new(()),
        state: Mutex::new(WorkerState::new()),
        wake: Condvar::new(),
    });
    let worker_shared = Arc::clone(&shared);
    std::thread::Builder::new()
        .name("platformd-nginx-certbot".to_string())
        .spawn(move || worker_loop(&worker_shared))
        .map_err(|e| format!("cannot start certificate worker: {e}"))?;

    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(stream) => stream,
            Err(e) => {
                eprintln!("platform-nginx: accept: {e}");
                continue;
            }
        };
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        if let Err(e) = security::authorize(&stream, expected_uid) {
            let _ = protocol::write_response(&stream, &Response::Error { message: e });
            continue;
        }
        if let Err(e) = handle(&stream, &shared) {
            eprintln!("platform-nginx: {e}");
        }
    }
    Ok(())
}

fn handle(stream: &std::os::unix::net::UnixStream, shared: &Arc<Shared>) -> Result<(), String> {
    let raw = match protocol::read_request(stream, MAX_REQUEST_BYTES) {
        Ok(raw) => raw,
        Err(message) => {
            let _ = protocol::write_response(
                stream,
                &Response::Error {
                    message: message.clone(),
                },
            );
            return Err(message);
        }
    };
    let parsed = match protocol::parse(&raw) {
        Ok(req) => req,
        Err(message) => {
            let _ = protocol::write_response(
                stream,
                &Response::Error {
                    message: message.clone(),
                },
            );
            return Err(message);
        }
    };
    let response = match parsed {
        Request::Ping => Response::Pong,
        Request::Apply { generation, routes } => apply(shared, generation, &routes),
    };
    protocol::write_response(stream, &response)
}

fn read_last_generation(root: &std::path::Path) -> u64 {
    std::fs::read_to_string(root.join(GENERATION_FILE))
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn persist_generation(root: &std::path::Path, generation: u64) -> Result<(), String> {
    nginx::routes::write_atomic(&root.join(GENERATION_FILE), format!("{generation}\n"))
}

fn collect_certs(
    routes: &[Route],
    options: &Options,
    policy: IssuePolicy,
) -> BTreeMap<String, CertOutcome> {
    let mut certs = BTreeMap::new();
    if options.ingress_mode != IngressMode::Public {
        return certs;
    }
    for route in routes {
        let host = route.host.to_string();
        certs.insert(
            host.clone(),
            nginx::tls::resolve_cert(&host, options, policy),
        );
    }
    if let Some(console_host) = options.console_host.as_deref() {
        certs.insert(
            console_host.to_string(),
            nginx::tls::resolve_cert(console_host, options, policy),
        );
    }
    certs
}

pub fn publish_generation(
    generation: u64,
    routes: &[Route],
    options: &Options,
    certs: &BTreeMap<String, CertOutcome>,
) -> Result<(), String> {
    let layout = nginx::Layout::at(&options.nginx_root);
    let branding = nginx::pages::PageBranding::load(options);
    let (waking, not_found, server_error) = nginx::pages::render_pages(&branding);
    let has_ready_tls = options.ingress_mode == IngressMode::Public
        && certs
            .values()
            .any(|outcome| matches!(outcome, CertOutcome::Ready(_)));
    let publication = nginx::Publication {
        layout: &layout,
        routes,
        config: nginx::render_generation_with_options(routes, generation, options, certs),
        default_server: nginx::bootstrap::default_server_block_for(
            &options.waking_root,
            options.ingress_mode,
            &options.acme_webroot,
            has_ready_tls,
        ),
        bootstrap: nginx::bootstrap::bootstrap_block(&layout.live(), &options.waking_root),
        waking_page: Some((&options.waking_root, &waking)),
        not_found_page: Some((&options.waking_root, &not_found)),
        server_error_page: Some((&options.waking_root, &server_error)),
        validate: options.reload,
    };
    nginx::publish(&publication)?;
    Ok(())
}

fn apply(shared: &Arc<Shared>, generation: u64, routes: &[Route]) -> Response {
    let options = &shared.options;
    let last = read_last_generation(&options.nginx_root);
    if generation < last {
        return Response::Error {
            message: format!("stale generation {generation} (last applied {last})"),
        };
    }
    if let Err(message) = nginx::validate_route_hosts(options, routes) {
        return Response::Error { message };
    }

    let certs = collect_certs(routes, options, IssuePolicy::CheckOnly);
    let _publish_guard = lock(&shared.publish_lock);
    if let Err(message) = publish_generation(generation, routes, options, &certs) {
        return Response::Error { message };
    }
    if let Err(err) = persist_generation(&options.nginx_root, generation) {
        return Response::Error {
            message: format!("applied generation {generation}, but failed to persist it: {err}"),
        };
    }
    {
        let mut state = lock(&shared.state);
        state.latest = Some(ApplySnapshot {
            generation,
            routes: routes.to_vec(),
            options: options.clone(),
            certs,
        });
    }
    shared.wake.notify_all();
    Response::Applied
}

fn env_secs(name: &str, default_secs: u64) -> Duration {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.parse::<u64>().ok())
        .filter(|secs| *secs > 0)
        .map_or_else(|| Duration::from_secs(default_secs), Duration::from_secs)
}

fn certbot_enabled(options: &Options) -> bool {
    options.ingress_mode == IngressMode::Public
        && options.tls_mode == TlsMode::Certbot
        && options.reload
}

fn worker_loop(shared: &Arc<Shared>) {
    let retry = env_secs("PLATFORM_NGINX_CERTBOT_RETRY_SECS", CERTBOT_RETRY_SECS);
    let renewal_interval = env_secs("PLATFORM_NGINX_RENEWAL_CHECK_SECS", RENEWAL_CHECK_SECS);
    let can_issue = certbot_enabled(&shared.options);
    loop {
        let (snapshot, hosts) = {
            let mut state = lock(&shared.state);
            loop {
                let now = Instant::now();
                let periodic =
                    now.saturating_duration_since(state.last_renewal) >= renewal_interval;
                if periodic {
                    state.last_renewal = now;
                }
                let Some(snapshot) = state.latest.clone() else {
                    let (guard, _) = shared
                        .wake
                        .wait_timeout(state, renewal_interval)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    state = guard;
                    continue;
                };
                if can_issue {
                    let mut hosts = Vec::new();
                    if periodic {
                        hosts.extend(snapshot.certs.keys().cloned());
                    } else {
                        for (host, outcome) in &snapshot.certs {
                            if matches!(outcome, CertOutcome::Pending(_))
                                && state
                                    .backoff_until
                                    .get(host)
                                    .is_none_or(|until| now >= *until)
                            {
                                hosts.push(host.clone());
                            }
                        }
                    }
                    if !hosts.is_empty() {
                        break (snapshot, hosts);
                    }
                }
                let mut next = state.last_renewal + renewal_interval;
                if can_issue {
                    for (host, outcome) in &snapshot.certs {
                        if !matches!(outcome, CertOutcome::Pending(_)) {
                            continue;
                        }
                        if let Some(until) = state.backoff_until.get(host) {
                            if *until > now && *until < next {
                                next = *until;
                            }
                        }
                    }
                }
                let wait = next.saturating_duration_since(now);
                let (guard, _) = shared
                    .wake
                    .wait_timeout(state, wait)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state = guard;
            }
        };
        let updates = process_hosts(shared, &snapshot, &hosts, retry);
        if updates.hosts.is_empty() {
            continue;
        }
        publish_updates(shared, &snapshot, &updates, retry);
    }
}

struct CertUpdates {
    hosts: BTreeMap<String, CertOutcome>,
    force_publish: bool,
}

fn process_hosts(
    shared: &Shared,
    snapshot: &ApplySnapshot,
    hosts: &[String],
    retry: Duration,
) -> CertUpdates {
    let mut updates = CertUpdates {
        hosts: BTreeMap::new(),
        force_publish: false,
    };
    for host in hosts {
        let checked = nginx::tls::resolve_cert(host, &shared.options, IssuePolicy::CheckOnly);
        let checked_pending = matches!(checked, CertOutcome::Pending(_));
        let outcome = if checked_pending {
            nginx::tls::resolve_cert(host, &shared.options, IssuePolicy::AllowIssue)
        } else {
            checked
        };
        match &outcome {
            CertOutcome::Ready(_) => {
                if checked_pending || snapshot.certs.get(host) != Some(&outcome) {
                    updates.force_publish = true;
                }
                updates.hosts.insert(host.clone(), outcome);
                lock(&shared.state).backoff_until.remove(host);
            }
            CertOutcome::Pending(reason) => {
                eprintln!("platform-nginx: certificate issuance pending for {host}: {reason}");
                lock(&shared.state)
                    .backoff_until
                    .insert(host.clone(), Instant::now() + retry);
                updates.hosts.insert(host.clone(), outcome);
            }
        }
    }
    updates
}

fn publish_updates(
    shared: &Shared,
    snapshot: &ApplySnapshot,
    updates: &CertUpdates,
    retry: Duration,
) {
    let _publish_guard = lock(&shared.publish_lock);
    let mut state = lock(&shared.state);
    let Some(latest) = state.latest.clone() else {
        return;
    };
    if latest.generation != snapshot.generation {
        return;
    }
    let mut merged = latest.clone();
    let mut changed = false;
    for (host, outcome) in &updates.hosts {
        let previous = merged.certs.get(host);
        let readiness_changed = match (previous, outcome) {
            (Some(CertOutcome::Ready(a)), CertOutcome::Ready(b)) => a != b,
            (Some(CertOutcome::Ready(_)), CertOutcome::Pending(_))
            | (Some(CertOutcome::Pending(_)), CertOutcome::Ready(_)) => true,
            _ => false,
        };
        if readiness_changed {
            changed = true;
        }
        merged.certs.insert(host.clone(), outcome.clone());
    }
    if !updates.force_publish && !changed {
        state.latest = Some(merged);
        return;
    }
    match publish_generation(
        latest.generation,
        &latest.routes,
        &latest.options,
        &merged.certs,
    ) {
        Ok(()) => state.latest = Some(merged),
        Err(err) => {
            eprintln!(
                "platform-nginx: failed to publish certificates for generation {}: {err}",
                latest.generation
            );
            for host in updates.hosts.keys() {
                if matches!(merged.certs.get(host), Some(CertOutcome::Ready(_))) {
                    state
                        .backoff_until
                        .insert(host.clone(), Instant::now() + retry);
                }
            }
        }
    }
}
