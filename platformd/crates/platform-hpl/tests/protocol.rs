use platform_domain::{Host, Name, Port, Route};
use platform_hpl::{DecodeError, Request, Response, MAX_ROUTES};

fn route(name: &str, port: u16) -> Route {
    Route {
        name: Name::new(name).expect("valid name"),
        host: Host::new(format!("{name}.example.test")).expect("valid host"),
        port: Port::new(port).expect("valid port"),
    }
}

#[test]
fn ping_roundtrip() {
    let wire = Request::Ping.encode().expect("encode");
    assert_eq!(wire, "HPL/1 PING\n\n");
    assert_eq!(Request::decode(&wire).expect("decode"), Request::Ping);
    assert_eq!(
        Response::decode(&Response::Pong.encode()).expect("decode"),
        Response::Pong
    );
}

#[test]
fn apply_roundtrip() {
    let request = Request::Apply {
        generation: 7,
        routes: vec![route("go-hello", 8101), route("py-worker", 8123)],
    };
    let wire = request.encode().expect("encode");
    assert!(wire.starts_with("HPL/1 APPLY 7\n"));
    assert!(wire.contains("go-hello go-hello.example.test 8101\n"));
    assert!(wire.ends_with("\n\n"));
    assert_eq!(Request::decode(&wire).expect("decode"), request);
}

#[test]
fn rejects_foreign_protocols_and_verbs() {
    assert!(Request::decode("HTTP/1.1 GET\n\n").is_err());
    assert!(Request::decode("HPL/1 DELETE 1\n").is_err());
    assert!(Request::decode("").is_err());
    assert!(Response::decode("HPL/1 PING\n\n").is_err());
    assert!(Response::decode("HTTP/1.1 200 OK\n\n").is_err());
}

#[test]
fn rejects_zero_generation_and_malformed_routes() {
    assert!(Request::Apply {
        generation: 0,
        routes: vec![]
    }
    .encode()
    .is_err());
    assert!(Request::decode("HPL/1 APPLY 0\n\n").is_err());
    assert!(Request::decode("HPL/1 APPLY 3\nGo-hello 8101\n\n").is_err());
    assert!(Request::decode("HPL/1 APPLY 3\ngo-hello 80\n\n").is_err());
    assert!(Request::decode("HPL/1 APPLY 3\ngo-hello 8101 extra\n\n").is_err());
    assert!(Request::decode("HPL/1 APPLY x\n\n").is_err());
    assert!(Request::decode("HPL/1 PING\n").is_err());
    assert!(Request::decode("HPL/1 PING extra\n\n").is_err());
    assert!(Request::decode("HPL/1 PING\ngo-hello a.test 8101\n\n").is_err());
    assert!(Request::decode("HPL/1 APPLY 1 extra\n\n").is_err());
    assert!(
        Request::decode("HPL/1 APPLY 1\napp-a a.test 8101\napp-a b.test 8102\n\n").is_err(),
        "duplicate route names must be rejected"
    );
    assert!(
        Request::decode("HPL/1 APPLY 1\napp-a same.test 8101\napp-b same.test 8102\n\n").is_err(),
        "duplicate route hosts must be rejected"
    );
    assert!(Response::decode("HPL/1 OK\n").is_err());
    assert!(Response::decode("HPL/1 OK extra\n\n").is_err());
    assert!(Response::decode("HPL/1 PONG extra\n\n").is_err());
}

#[test]
fn rejects_more_than_the_route_cap() {
    let routes: Vec<Route> = (0..101).map(|i| route(&format!("app-{i}"), 8100)).collect();
    assert!(Request::Apply {
        generation: 1,
        routes
    }
    .encode()
    .is_err());
}

#[test]
fn decode_rejects_more_than_the_route_cap() {
    fn apply_wire(routes: usize) -> String {
        use std::fmt::Write as _;
        let mut wire = String::from("HPL/1 APPLY 1\n");
        for i in 0..routes {
            writeln!(wire, "app-{i} app-{i}.example.test 8100")
                .expect("writing to a String cannot fail");
        }
        wire.push('\n');
        wire
    }

    let Request::Apply { routes, .. } =
        Request::decode(&apply_wire(MAX_ROUTES)).expect("decode at cap")
    else {
        panic!("expected apply");
    };
    assert_eq!(routes.len(), MAX_ROUTES);
    assert!(matches!(
        Request::decode(&apply_wire(MAX_ROUTES + 1)),
        Err(DecodeError::TooManyRoutes(n)) if n == MAX_ROUTES + 1
    ));
}

#[test]
fn error_payloads_are_single_line() {
    let wire = Response::Error {
        message: "bad\tstuff\nhere".into(),
    }
    .encode();
    let first = wire.lines().next().expect("line");
    assert!(first.starts_with("HPL/1 ERR"));
    assert!(!first.contains('\t'));
    match Response::decode(&wire).expect("decode") {
        Response::Error { message } => assert_eq!(message, "bad stuff here"),
        other => panic!("expected error, got {other:?}"),
    }
}
