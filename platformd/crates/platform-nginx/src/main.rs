use platform_nginx::{nginx, protocol, security};
use std::time::Duration;

const MAX_REQUEST_BYTES: usize = 32 * 1024;
const GENERATION_FILE: &str = "generation.txt";

fn parse_options(args: &[String]) -> protocol::Options {
    match protocol::Options::from_args(args) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("platform-nginx: {err}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(mode) = args.first().map(String::as_str) {
        match mode {
            "--selftest" => {
                if args.len() > 1 {
                    eprintln!("platform-nginx: unexpected arguments after --selftest");
                    std::process::exit(2);
                }
                selftest();
                return;
            }
            "--waking-page" => {
                if args.len() > 1 {
                    eprintln!("platform-nginx: unexpected arguments after --waking-page");
                    std::process::exit(2);
                }
                print!("{}", nginx::WAKING_PAGE);
                return;
            }
            "--render-check" => {
                let options = parse_options(&args[1..]);
                print!("{}", nginx::render(&sample_routes(), &options.waking_root));
                return;
            }
            "--bootstrap-check" => {
                let options = parse_options(&args[1..]);
                print!(
                    "{}",
                    nginx::bootstrap::bootstrap_block(
                        &options.nginx_root.join("active"),
                        &options.waking_root
                    )
                );
                return;
            }
            _ => {}
        }
    }

    serve(&parse_options(&args));
}

fn serve(options: &protocol::Options) {
    let listener = match protocol::bind(&options.socket) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("platform-nginx: {e}");
            std::process::exit(1);
        }
    };
    let expected_uid = match security::expected_uid() {
        Ok(uid) => uid,
        Err(e) => {
            eprintln!("platform-nginx: {e}");
            std::process::exit(1);
        }
    };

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
            let _ =
                protocol::write_response(&stream, &platform_hpl::Response::Error { message: e });
            continue;
        }
        if let Err(e) = handle(&stream, options) {
            eprintln!("platform-nginx: {e}");
        }
    }
}

fn handle(
    stream: &std::os::unix::net::UnixStream,
    options: &protocol::Options,
) -> Result<(), String> {
    let raw = match protocol::read_request(stream, MAX_REQUEST_BYTES) {
        Ok(raw) => raw,
        Err(message) => {
            let _ = protocol::write_response(
                stream,
                &platform_hpl::Response::Error {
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
                &platform_hpl::Response::Error {
                    message: message.clone(),
                },
            );
            return Err(message);
        }
    };
    let response = match parsed {
        platform_hpl::Request::Ping => platform_hpl::Response::Pong,
        platform_hpl::Request::Apply { generation, routes } => apply(generation, &routes, options),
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

fn apply(
    generation: u64,
    routes: &[platform_domain::Route],
    options: &protocol::Options,
) -> platform_hpl::Response {
    let last = read_last_generation(&options.nginx_root);
    if generation < last {
        return platform_hpl::Response::Error {
            message: format!("stale generation {generation} (last applied {last})"),
        };
    }
    let layout = nginx::Layout::at(&options.nginx_root);
    let publication = nginx::Publication {
        layout: &layout,
        routes,
        config: nginx::render_generation(routes, generation, &options.waking_root),
        default_server: nginx::bootstrap::default_server_block(&options.waking_root),
        bootstrap: nginx::bootstrap::bootstrap_block(&layout.live(), &options.waking_root),
        waking_page: Some((&options.waking_root, nginx::WAKING_PAGE)),
        not_found_page: Some((&options.waking_root, nginx::NOT_FOUND_PAGE)),
        server_error_page: Some((&options.waking_root, nginx::SERVER_ERROR_PAGE)),
        validate: options.reload,
    };
    match nginx::publish(&publication) {
        Ok(_) => {
            if let Err(err) = persist_generation(&options.nginx_root, generation) {
                return platform_hpl::Response::Error {
                    message: format!(
                        "applied generation {generation}, but failed to persist it: {err}"
                    ),
                };
            }
            platform_hpl::Response::Applied
        }
        Err(message) => platform_hpl::Response::Error { message },
    }
}

fn sample_routes() -> Vec<platform_domain::Route> {
    vec![
        platform_domain::Route {
            name: platform_domain::Name::new("go-hello").expect("valid"),
            host: platform_domain::Host::new("go-hello.example.test").expect("valid"),
            port: platform_domain::Port::new(8101).expect("valid"),
        },
        platform_domain::Route {
            name: platform_domain::Name::new("py-worker").expect("valid"),
            host: platform_domain::Host::new("py-worker.example.test").expect("valid"),
            port: platform_domain::Port::new(8102).expect("valid"),
        },
    ]
}

fn selftest() {
    let routes = sample_routes();
    let config = nginx::render(&routes, std::path::Path::new(nginx::bootstrap::WAKING_ROOT));
    assert!(
        config.contains("server_name go-hello.example.test;"),
        "rendered nginx config must name the first route's host; got: {config}"
    );
    assert!(
        config.contains("upstream app_go_hello {"),
        "rendered nginx config must define upstream for first route; got: {config}"
    );
    assert!(
        config.contains("server 127.0.0.1:8101;"),
        "rendered nginx config must target the first route's port; got: {config}"
    );
    assert!(
        config.contains("proxy_pass http://app_go_hello;"),
        "rendered nginx config must proxy to the first route's upstream; got: {config}"
    );
    assert!(
        config.contains("server_name py-worker.example.test;"),
        "rendered nginx config must name the second route's host; got: {config}"
    );

    let ping = platform_hpl::Request::Ping.encode().expect("encode");
    assert_eq!(
        protocol::parse(&ping).expect("decode"),
        platform_hpl::Request::Ping,
        "a Ping must survive encode/decode; encoded as: {ping}"
    );

    let apply = platform_hpl::Request::Apply {
        generation: 1,
        routes,
    }
    .encode()
    .expect("encode");
    assert!(
        protocol::parse(&apply).is_ok(),
        "an Apply request must parse; encoded as: {apply}"
    );

    assert!(
        nginx::WAKING_PAGE.contains("Waking up"),
        "the waking page must tell the visitor the app is starting; got: {}",
        nginx::WAKING_PAGE
    );
    assert!(
        nginx::SERVER_ERROR_PAGE.contains("Something broke"),
        "the error page must explain an internal failure; got: {}",
        nginx::SERVER_ERROR_PAGE
    );
    println!("helper selftest ok");
}
