use platform_core::{Name, Port, Request, Response, Route};
use platform_runtime::helper::{ApplyOutcome, HelperClient};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::sync::mpsc;

fn socket_path(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platform-helper-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("helper.sock")
}

fn spawn_stub(
    path: std::path::PathBuf,
    reply: Response,
) -> (mpsc::Receiver<()>, std::thread::JoinHandle<String>) {
    let (ready_tx, ready_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let listener = UnixListener::bind(&path).unwrap();
        ready_tx.send(()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut raw = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            raw.push_str(&line);
            if raw.ends_with("\n\n") {
                break;
            }
        }
        let mut stream = stream;
        stream.write_all(reply.encode().as_bytes()).unwrap();
        stream.flush().unwrap();
        raw
    });
    (ready_rx, handle)
}

fn route(name: &str, port: u16) -> Route {
    Route {
        name: Name::new(name).unwrap(),
        host: platform_core::Host::new(format!("{name}.example.test")).unwrap(),
        port: Port::new(port).unwrap(),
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
fn reports_helper_unavailable_as_pending() {
    let path = socket_path("absent");
    let client = HelperClient::at(&path);
    let routes = vec![route("go-hello", 8101)];
    let (outcome, pending) = client.apply_or_report(1, &routes);
    assert!(
        matches!(outcome, ApplyOutcome::HelperUnavailable(_)),
        "{outcome:?}"
    );
    assert_eq!(
        pending, routes,
        "pending routes are retained for the next tick"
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
    let (outcome, pending) = client.apply_or_report(1, &[route("go-hello", 8101)]);
    assert_eq!(
        outcome,
        ApplyOutcome::HelperRejected("nginx -t failed".into())
    );
    assert!(pending.is_empty());
    server.join().unwrap();
}
