use platform_nginx::{nginx, protocol, server};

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
                let certs = std::collections::BTreeMap::new();
                print!(
                    "{}",
                    nginx::render_generation_with_options(&sample_routes(), 0, &options, &certs)
                );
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

    let options = parse_options(&args);
    if let Err(err) = server::serve(&options) {
        eprintln!("platform-nginx: {err}");
        std::process::exit(1);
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
