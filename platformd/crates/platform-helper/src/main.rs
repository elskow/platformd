use platform_helper::{nginx, protocol, security};

const MAX_REQUEST_BYTES: usize = 16 * 1024;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--selftest") {
        selftest();
        return;
    }
    if args.iter().any(|arg| arg == "--waking-page") {
        print!("{}", nginx::WAKING_PAGE);
        return;
    }
    if args.iter().any(|arg| arg == "--render-check") {
        print!("{}", nginx::render(&sample_routes()));
        return;
    }
    if args.iter().any(|arg| arg == "--bootstrap-check") {
        print!(
            "{}",
            nginx::bootstrap::bootstrap_block(
                std::path::Path::new("/var/lib/platform/routes"),
                std::path::Path::new(nginx::bootstrap::WAKING_ROOT),
            )
        );
        return;
    }

    serve(&protocol::Options::from_args(&args));
}

fn serve(options: &protocol::Options) {
    let listener = match protocol::bind(&options.socket) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("platform-helper: {e}");
            std::process::exit(1);
        }
    };
    let expected_uid = security::expected_uid();

    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(stream) => stream,
            Err(e) => {
                eprintln!("platform-helper: accept: {e}");
                continue;
            }
        };

        if let Err(e) = security::authorize(&stream, expected_uid) {
            let _ =
                protocol::write_response(&stream, &platform_core::Response::Error { message: e });
            continue;
        }
        if let Err(e) = handle(&stream, options) {
            eprintln!("platform-helper: {e}");
        }
    }
}

fn handle(
    stream: &std::os::unix::net::UnixStream,
    options: &protocol::Options,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;

    let raw = protocol::read_request(stream, MAX_REQUEST_BYTES)?;
    let response = match protocol::parse(&raw)? {
        platform_core::Request::Ping => platform_core::Response::Pong,
        platform_core::Request::Apply { generation, routes } => apply(generation, &routes, options),
    };
    protocol::write_response(stream, &response)
}

fn apply(
    generation: u64,
    routes: &[platform_core::Route],
    options: &protocol::Options,
) -> platform_core::Response {
    let layout = nginx::Layout::at(&options.nginx_root);
    let publication = nginx::Publication {
        layout: &layout,
        routes,
        config: nginx::render_generation(routes, generation),
        default_server: nginx::bootstrap::default_server_block(),
        bootstrap: nginx::bootstrap::bootstrap_block(
            &layout.live(),
            std::path::Path::new(nginx::bootstrap::WAKING_ROOT),
        ),
        waking_page: Some((
            std::path::Path::new(nginx::bootstrap::WAKING_ROOT),
            nginx::WAKING_PAGE,
        )),
        validate: options.reload,
    };
    match nginx::publish(&publication) {
        Ok(_) => platform_core::Response::Applied,
        Err(message) => platform_core::Response::Error { message },
    }
}

fn sample_routes() -> Vec<platform_core::Route> {
    vec![
        platform_core::Route {
            name: platform_core::Name::new("go-hello").expect("valid"),
            host: platform_core::Host::new("go-hello.example.test").expect("valid"),
            port: platform_core::Port::new(8101).expect("valid"),
        },
        platform_core::Route {
            name: platform_core::Name::new("py-worker").expect("valid"),
            host: platform_core::Host::new("py-worker.example.test").expect("valid"),
            port: platform_core::Port::new(8102).expect("valid"),
        },
    ]
}

fn selftest() {
    let routes = sample_routes();
    let config = nginx::render(&routes);
    assert!(config.contains("server_name go-hello.example.test;"));
    assert!(config.contains("proxy_pass http://127.0.0.1:8101;"));
    assert!(config.contains("server_name py-worker.example.test;"));

    let ping = platform_core::Request::Ping.encode().expect("encode");
    assert_eq!(
        protocol::parse(&ping).expect("decode"),
        platform_core::Request::Ping
    );

    let apply = platform_core::Request::Apply {
        generation: 1,
        routes,
    }
    .encode()
    .expect("encode");
    assert!(protocol::parse(&apply).is_ok());

    assert!(nginx::WAKING_PAGE.contains("Waking up"));
    println!("helper selftest ok");
}
