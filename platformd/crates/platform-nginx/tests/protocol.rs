//! The helper parses the privileged side of the socket protocol, so an
//! unbounded read here is a memory denial of service against a root process.

use std::io::Write;

/// The peer must be dropped before joining the writer: while the reading end is
/// alive, a writer blocked on a full socket buffer never returns.
fn read_refusing(raw: &[u8], limit: usize) -> String {
    let (mut client, server) = std::os::unix::net::UnixStream::pair().expect("fixture: pair");
    let writer = std::thread::spawn({
        let raw = raw.to_vec();
        move || {
            // The reader hangs up mid-write; that error is the point of the test.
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
    // One line, no terminator: the old reader buffered all of it before checking.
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
