mod support;

use platform_domain::{Name, Port, Route};
use platform_hpl::{Request, Response};
use platformd::auth::{Accounts, AuthState, Sessions};
use platformd::context::Api;
use platformd::reconcile::Reconcile;
use platformd::runtime::config::Config;
use platformd::runtime::helper::{ApplyOutcome, HelperClient};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

fn socket_path(tag: &str) -> std::path::PathBuf {
    let dir = support::temp_base().join(format!("platform-nginx-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture: helper socket dir");
    dir.join("helper.sock")
}

fn spawn_stub(
    path: std::path::PathBuf,
    reply: Response,
) -> (mpsc::Receiver<()>, std::thread::JoinHandle<String>) {
    let (ready_tx, ready_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let listener = UnixListener::bind(path).expect("fixture: stub binds the socket");
        ready_tx.send(()).expect("fixture: stub signals ready");
        let (stream, _) = listener.accept().expect("fixture: stub accepts a client");
        let mut reader = BufReader::new(&stream);
        let mut raw = String::new();
        loop {
            let mut line = String::new();
            if reader
                .read_line(&mut line)
                .expect("fixture: stub reads a line")
                == 0
            {
                break;
            }
            raw.push_str(&line);
            if raw.ends_with("\n\n") {
                break;
            }
        }
        let mut stream = stream;
        stream
            .write_all(reply.encode().as_bytes())
            .expect("fixture: stub writes the reply");
        stream.flush().expect("fixture: stub flushes the reply");
        raw
    });
    (ready_rx, handle)
}

fn route(name: &str, port: u16) -> Route {
    Route {
        name: Name::new(name).expect("fixture: valid app name"),
        host: platform_domain::Host::new(format!("{name}.example.test"))
            .expect("fixture: valid host"),
        port: Port::new(port).expect("fixture: valid port"),
    }
}

#[test]
fn sends_ping_and_parses_pong() {
    let path = socket_path("ping");
    let (ready, server) = spawn_stub(path.clone(), Response::Pong);
    ready.recv().unwrap();
    let client = HelperClient::at(&path);
    assert_eq!(client.ping().unwrap(), Response::Pong);
    assert_eq!(server.join().unwrap(), Request::Ping.encode().unwrap());
}

#[test]
fn sends_apply_with_full_route_table() {
    let path = socket_path("apply");
    let (ready, server) = spawn_stub(path.clone(), Response::Applied);
    ready.recv().unwrap();
    let client = HelperClient::at(&path);
    let routes = vec![route("go-hello", 8101), route("py-worker", 8102)];
    assert_eq!(client.apply(9, &routes).unwrap(), Response::Applied);
    let sent = server.join().unwrap();
    assert_eq!(
        sent,
        Request::Apply {
            generation: 9,
            routes
        }
        .encode()
        .unwrap()
    );
}

#[test]
fn reports_helper_unavailable() {
    let path = socket_path("absent");
    let client = HelperClient::at(&path);
    let routes = vec![route("go-hello", 8101)];
    let outcome = client.send(&routes, 1);
    assert!(
        matches!(outcome, ApplyOutcome::HelperUnavailable(_)),
        "{outcome:?}"
    );
}

#[test]
fn surfaces_helper_rejection() {
    let path = socket_path("reject");
    let (ready, server) = spawn_stub(
        path.clone(),
        Response::Error {
            message: "nginx -t failed".into(),
        },
    );
    ready.recv().unwrap();
    let client = HelperClient::at(&path);
    let outcome = client.send(&[route("go-hello", 8101)], 1);
    assert_eq!(
        outcome,
        ApplyOutcome::HelperRejected("nginx -t failed".into())
    );
    server.join().unwrap();
}

struct RecordingStub {
    stop: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<String>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl RecordingStub {
    fn spawn(path: &std::path::Path) -> Self {
        let listener = UnixListener::bind(path).expect("fixture: recording stub binds");
        listener
            .set_nonblocking(true)
            .expect("fixture: nonblocking listener");
        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop_thread = Arc::clone(&stop);
        let recorded = Arc::clone(&requests);
        let handle = std::thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut reader = BufReader::new(&stream);
                        let mut raw = String::new();
                        loop {
                            let mut line = String::new();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                break;
                            }
                            raw.push_str(&line);
                            if raw.ends_with("\n\n") {
                                break;
                            }
                        }
                        recorded.lock().expect("requests").push(raw);
                        stream
                            .write_all(Response::Applied.encode().as_bytes())
                            .expect("fixture: stub replies");
                        let _ = stream.flush();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            stop,
            requests,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().expect("requests").clone()
    }
}

impl Drop for RecordingStub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn branding_only_change_reapplies_routes_to_helper() {
    let home = support::home("platformd-helper-publication", None);
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    std::fs::create_dir_all(home.join("envs")).expect("envs");
    let env_path = home.join("envs/go-hello.env");
    std::fs::write(&env_path, "K=v").expect("env");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&env_path, std::fs::Permissions::from_mode(0o600))
            .expect("env mode");
    }
    std::fs::write(
        home.join("apps.yaml"),
        format!(
            "apps:\n  - name: go-hello\n    image: ghcr.io/x/go-hello@sha256:{digest}\n    port: 8101\n    env_file: go-hello.env\nroutes:\n  - name: go-hello\n"
        ),
    )
    .expect("apps.yaml");
    let socket = home.join("helper.sock");
    let raw = format!(
        "manage_systemd = false\n[spec]\npath = \"apps.yaml\"\n[dns]\nsuffix = \"example.com\"\n[paths]\nports_tbl = \"ports.tbl\"\nenv_files = \"envs\"\nstate = \"state.json\"\nsnapshot = \"status.json\"\nhelper_socket = \"{}\"\n",
        socket.display()
    );
    let config = Config::parse(&raw).expect("config");
    let api = Arc::new(Api::new_with_config_path(
        config,
        home.join("config.toml"),
        home.clone(),
        Arc::new(AtomicBool::new(false)),
        AuthState::new(Accounts::default(), Sessions::default()),
    ));
    let stub = RecordingStub::spawn(&socket);
    let reconcile = Reconcile::for_api(&api);
    let first = reconcile.tick().expect("first tick");
    assert_eq!(first.routes, 1, "{first}");
    let after_first = stub.requests();
    assert_eq!(after_first.len(), 1, "first tick publishes routes");
    reconcile.tick().expect("second tick");
    assert_eq!(
        stub.requests().len(),
        1,
        "unchanged routes and branding skip helper"
    );

    let mut updated = (*api.config()).clone();
    updated.branding.name = "Acme Cloud".into();
    api.apply_config(updated);
    reconcile.tick().expect("branding tick");
    let after_branding = stub.requests();
    assert_eq!(
        after_branding.len(),
        2,
        "branding-only change republishes pages"
    );
    assert_eq!(
        after_branding[1], after_branding[0],
        "helper receives identical routes on branding-only change"
    );
    reconcile.tick().expect("settled tick");
    assert_eq!(stub.requests().len(), 2, "unchanged again skips helper");
}
