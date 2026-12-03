//! Request-parsing contracts: origin comparison, body limits, and header caps.
//!
//! These are the failure modes that silently accept input rather than refuse it,
//! so each one asserts on the refusal, not on the happy path.

use platformd::transport::{ReadOutcome, Request};
use std::collections::BTreeMap;
use std::io::Write;

fn request(headers: &[(&str, &str)]) -> Request {
    Request {
        method: "POST".to_string(),
        path: "/api/x".to_string(),
        query: BTreeMap::new(),
        headers: headers
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect(),
        body: String::new(),
        client_ip: None,
    }
}

/// Serve one crafted request to `Request::read` over a real socket pair.
fn read_raw(raw: String) -> ReadOutcome {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("fixture: bind");
    let addr = listener.local_addr().expect("fixture: addr");
    let writer = std::thread::spawn(move || {
        let (mut client, _) = listener.accept().expect("fixture: accept");
        let _ = client.write_all(raw.as_bytes());
    });
    let mut stream = std::net::TcpStream::connect(addr).expect("fixture: connect");
    let outcome = Request::read(&mut stream);
    writer.join().expect("fixture: writer");
    outcome
}

#[test]
fn different_ipv6_hosts_are_not_the_same_origin() {
    // Splitting the authority on ':' alone reduced both sides to "[" and made
    // every IPv6 origin compare equal to every other one.
    let crossed = request(&[
        ("origin", "http://[2001:db8::1]:8200"),
        ("host", "[2001:db8:dead::2]:8200"),
    ]);
    assert!(
        !crossed.same_origin(),
        "a foreign IPv6 origin must not pass the same-origin check"
    );
}

#[test]
fn a_matching_ipv6_origin_passes() {
    let same = request(&[
        ("origin", "http://[2001:db8::1]:8200"),
        ("host", "[2001:db8::1]:8200"),
    ]);
    assert!(same.same_origin(), "the same IPv6 host is the same origin");
}

#[test]
fn userinfo_and_ports_do_not_change_the_host() {
    let same = request(&[
        ("origin", "http://user:secret@console.example.com:8200"),
        ("host", "console.example.com"),
    ]);
    assert!(same.same_origin(), "userinfo and port are not the host");
    let crossed = request(&[
        ("origin", "http://evil.example.com"),
        ("host", "console.example.com"),
    ]);
    assert!(!crossed.same_origin(), "a different host must be refused");
}

#[test]
fn a_body_over_the_limit_is_refused_not_truncated() {
    let body = format!(r#"{{"pad":"{}"}}"#, "a".repeat(40_000));
    let outcome = read_raw(format!(
        "POST /api/x HTTP/1.1\r\nHost: h\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ));
    assert!(
        matches!(outcome, ReadOutcome::TooLarge),
        "an oversized body must be refused so the caller can answer 413"
    );
}

#[test]
fn a_body_within_the_limit_is_read_whole() {
    let body = r#"{"pad":"small"}"#;
    let outcome = read_raw(format!(
        "POST /api/x HTTP/1.1\r\nHost: h\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ));
    match outcome {
        ReadOutcome::Request(request) => assert_eq!(request.body, body, "the body must be intact"),
        other => panic!("expected a request, got {other:?}"),
    }
}

#[test]
fn an_unterminated_header_line_is_refused() {
    // A line longer than the cap with no newline must be rejected by the bounded
    // read, not buffered in full first.
    let outcome = read_raw(format!(
        "GET / HTTP/1.1\r\nX-Pad: {}",
        "a".repeat(64 * 1024)
    ));
    assert!(
        matches!(outcome, ReadOutcome::Malformed),
        "an over-long header line must be refused"
    );
}

#[test]
fn a_json_content_type_is_matched_exactly() {
    let json = request(&[("content-type", "application/json; charset=utf-8")]);
    assert!(json.wants_json(), "a charset parameter is still JSON");
    let jsonp = request(&[("content-type", "application/jsonp")]);
    assert!(!jsonp.wants_json(), "jsonp is not json");
}
