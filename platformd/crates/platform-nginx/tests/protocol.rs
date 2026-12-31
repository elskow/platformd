use std::io::Write;

fn read_refusing(raw: &[u8], limit: usize) -> String {
    let (mut client, server) = std::os::unix::net::UnixStream::pair().expect("fixture: pair");
    let writer = std::thread::spawn({
        let raw = raw.to_vec();
        move || {
            let _ = client.write_all(&raw);
        }
    });
    let error = platform_nginx::protocol::read_request(&server, limit).expect_err("must refuse");
    drop(server);
    writer.join().expect("fixture: writer");
    error
}

#[test]
fn a_request_over_the_limit_is_refused() {
    let error = read_refusing(&"x".repeat(64 * 1024).into_bytes(), 1024);
    assert!(
        error.contains("1024"),
        "the error must name the limit: {error}"
    );
}

#[test]
fn a_newline_free_line_cannot_grow_past_the_limit() {
    let error = read_refusing(&vec![b'y'; 32 * 1024], 512);
    assert!(
        error.contains("512"),
        "the error must name the limit: {error}"
    );
}

#[test]
fn a_request_within_the_limit_is_returned_whole() {
    let (mut client, server) = std::os::unix::net::UnixStream::pair().expect("fixture: pair");
    let payload = "{\"ping\":true}\n\n";
    client
        .write_all(payload.as_bytes())
        .expect("fixture: write");
    let raw = platform_nginx::protocol::read_request(&server, 4096).expect("within the limit");
    assert_eq!(raw, payload);
}

#[test]
fn an_unterminated_request_is_refused() {
    let error = read_refusing(b"HPL/1 PING\n", 4096);
    assert!(error.contains("unterminated"), "{error}");
}

#[test]
fn options_reject_unknown_flags_and_missing_values() {
    use platform_nginx::protocol::Options;
    assert!(Options::from_args(&["--bogus".into()]).is_err());
    assert!(Options::from_args(&["--socket".into()]).is_err());
    let err = Options::from_args(&["--socket".into(), "--no-reload".into()])
        .expect_err("a following flag must not be consumed as a value");
    assert!(err.contains("requires a value"), "{err}");
    let err = Options::from_args(&["--console-upstream".into(), "--bogus".into()])
        .expect_err("flag as value");
    assert!(err.contains("requires a value"), "{err}");
    let opts = Options::from_args(&["--socket=/tmp/test.sock".into(), "--no-reload".into()])
        .expect("valid options");
    assert_eq!(opts.socket, "/tmp/test.sock");
    assert!(!opts.reload);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table-driven test covers each option validator category"
)]
fn options_validate_hosts_addresses_paths_and_tls_pairs() {
    use platform_nginx::protocol::Options;
    assert!(Options::default().validate().is_ok());

    for value in [
        "bad_host.example.com",
        "-bad.example.com",
        "bad..example.com",
        "host:8080",
        "http://example.com",
        "bad host",
    ] {
        let args = vec!["--console-host".to_string(), value.to_string()];
        assert!(Options::from_args(&args).is_err(), "console-host {value}");
        let args = vec!["--dns-suffix".to_string(), value.to_string()];
        assert!(Options::from_args(&args).is_err(), "dns-suffix {value}");
    }
    for value in [
        "127.0.0.1",
        "127.0.0.1:0",
        "127.0.0.1:70000",
        "127.0.0.1:80;evil",
        "http://127.0.0.1:80",
        "[::1]:99999",
        "::1:80",
        "bad host:80",
    ] {
        let args = vec!["--console-upstream".to_string(), value.to_string()];
        assert!(
            Options::from_args(&args).is_err(),
            "console-upstream {value}"
        );
        let args = vec!["--status-bind".to_string(), value.to_string()];
        assert!(Options::from_args(&args).is_err(), "status-bind {value}");
    }
    let good = Options::from_args(&[
        "--console-host".into(),
        "console.example.com".into(),
        "--dns-suffix".into(),
        "apps.example.com".into(),
        "--console-upstream".into(),
        "[::1]:8200".into(),
        "--status-bind".into(),
        "localhost:8080".into(),
    ])
    .expect("valid host and address options");
    assert!(good.validate().is_ok());

    let path_flags = [
        "--socket",
        "--nginx-root",
        "--waking-root",
        "--acme-webroot",
        "--acme-dir",
        "--certbot-config-dir",
        "--certbot-bin",
        "--openssl-bin",
        "--pages-dir",
        "--branding-file",
    ];
    for flag in path_flags {
        let args = vec![flag.to_string(), "/tmp/bad path".to_string()];
        assert!(
            Options::from_args(&args).is_err(),
            "{flag} must reject unsafe paths"
        );
    }
    for flag in ["--tls-cert", "--tls-key"] {
        let cert_flag = if flag == "--tls-cert" {
            flag.to_string()
        } else {
            "--tls-cert".to_string()
        };
        let key_flag = if flag == "--tls-key" {
            flag.to_string()
        } else {
            "--tls-key".to_string()
        };
        let args = vec![
            cert_flag,
            "/tmp/bad cert".to_string(),
            key_flag,
            "/tmp/key.pem".to_string(),
        ];
        assert!(
            Options::from_args(&args).is_err(),
            "{flag} must validate path"
        );
    }

    assert!(
        Options::from_args(&["--tls-cert".into(), "/tmp/cert.pem".into()]).is_err(),
        "cert without key"
    );
    assert!(
        Options::from_args(&["--tls-key".into(), "/tmp/key.pem".into()]).is_err(),
        "key without cert"
    );
    assert!(
        Options::from_args(&["--tls-mode".into(), "wildcard".into()]).is_err(),
        "wildcard requires cert, key, suffix"
    );
    assert!(
        Options::from_args(&[
            "--tls-mode".into(),
            "wildcard".into(),
            "--tls-cert".into(),
            "/tmp/cert.pem".into(),
            "--tls-key".into(),
            "/tmp/key.pem".into(),
        ])
        .is_err(),
        "wildcard requires suffix"
    );
    assert!(
        Options::from_args(&[
            "--tls-mode".into(),
            "wildcard".into(),
            "--tls-cert".into(),
            "/tmp/cert.pem".into(),
            "--tls-key".into(),
            "/tmp/key.pem".into(),
            "--dns-suffix".into(),
            "apps.example.com".into(),
        ])
        .is_ok(),
        "complete wildcard options are valid"
    );
}

#[test]
fn invalid_platform_gid_fails_loudly() {
    std::env::set_var(platform_nginx::security::APPS_GID_ENV, "not-a-gid");
    let result = platform_nginx::protocol::platform_gid();
    std::env::remove_var(platform_nginx::security::APPS_GID_ENV);
    assert!(
        result.is_err(),
        "expected invalid gid error, got {result:?}"
    );
}
