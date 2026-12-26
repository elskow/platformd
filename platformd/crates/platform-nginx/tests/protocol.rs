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
    assert!(platform_nginx::protocol::Options::from_args(&["--bogus".into()]).is_err());
    assert!(platform_nginx::protocol::Options::from_args(&["--socket".into()]).is_err());
    let opts = platform_nginx::protocol::Options::from_args(&[
        "--socket=/tmp/test.sock".into(),
        "--no-reload".into(),
    ])
    .expect("valid options");
    assert_eq!(opts.socket, "/tmp/test.sock");
    assert!(!opts.reload);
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
