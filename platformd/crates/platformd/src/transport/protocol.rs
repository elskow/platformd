use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpStream;

pub const MAX_BODY_BYTES: usize = 16 * 1024;
/// Cap on one request or header line. The peer controls the length, so the read
/// itself is bounded, not just the total seen so far.
pub const MAX_LINE_BYTES: usize = 8 * 1024;
/// Cap on all header lines together.
pub const MAX_HEADER_BYTES: usize = 32 * 1024;

/// Why [`Request::read`] stopped. `Option` could not tell an empty connection from
/// a body too large to accept, and both need different answers.
#[derive(Debug)]
pub enum ReadOutcome {
    Request(Request),
    TooLarge,
    Malformed,
    Empty,
}

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub body: String,
    pub client_ip: Option<std::net::IpAddr>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn wants_json(&self) -> bool {
        self.header("content-type").is_some_and(|value| {
            value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case("application/json")
        })
    }

    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, Response> {
        if !self.wants_json() {
            return Err(Response::error(
                415,
                "This endpoint reads JSON: send Content-Type: application/json.",
            ));
        }
        serde_json::from_str::<T>(&self.body)
            .map_err(|e| Response::error(400, &format!("Malformed JSON: {e}")))
    }

    pub fn same_origin(&self) -> bool {
        let Some(origin) = self.header("origin") else {
            return true;
        };
        let Some(host) = self.header("host") else {
            return true;
        };
        match (
            authority(origin.split_once("://").map_or(origin, |(_, rest)| rest)),
            authority(host),
        ) {
            (Some(seen), Some(own)) => seen == own,
            _ => false,
        }
    }

    pub fn form(&self, name: &str) -> Option<String> {
        form_field(&self.body, name)
    }

    pub fn form_values(&self, name: &str) -> Vec<String> {
        form_field_values(&self.body, name)
    }

    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        crate::auth::parse_cookie(self.header("cookie"), name)
    }

    pub fn read(stream: &mut TcpStream) -> ReadOutcome {
        let mut reader = BufReader::new(&*stream);
        let mut line = String::new();
        match read_bounded(&mut reader, &mut line) {
            Some(0) => return ReadOutcome::Empty,
            Some(_) => {}
            None => return ReadOutcome::Malformed,
        }
        let mut parts = line.split_whitespace();
        let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
            return ReadOutcome::Malformed;
        };
        let method = method.to_string();
        let (path, query) = split_target(target);

        let mut headers = BTreeMap::new();
        let mut header_count = 0usize;
        let mut header_bytes = 0usize;
        loop {
            let mut header = String::new();
            match read_bounded(&mut reader, &mut header) {
                Some(0) => break,
                Some(_) => {}
                None => return ReadOutcome::Malformed,
            }
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            header_count += 1;
            header_bytes += header.len();
            if header_count > 100 || header_bytes > MAX_HEADER_BYTES {
                return ReadOutcome::Malformed;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
            }
        }

        let declared = headers
            .get("content-length")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        // Refuse rather than clamp: a truncated body would either fail confusingly
        // or, worse, parse as a document the client never sent.
        if declared > MAX_BODY_BYTES {
            return ReadOutcome::TooLarge;
        }
        let mut raw = vec![0u8; declared];
        if declared > 0 && reader.read_exact(&mut raw).is_err() {
            return ReadOutcome::Malformed;
        }

        ReadOutcome::Request(Request {
            method,
            path,
            query,
            headers,
            body: String::from_utf8_lossy(&raw).into_owned(),
            client_ip: stream.peer_addr().ok().map(|addr| addr.ip()),
        })
    }
}

/// One line, refusing to grow past [`MAX_LINE_BYTES`] no matter what the peer sends.
fn read_bounded(reader: &mut BufReader<&TcpStream>, out: &mut String) -> Option<usize> {
    let cap = u64::try_from(MAX_LINE_BYTES).unwrap_or(u64::MAX);
    let read = reader.by_ref().take(cap).read_line(out).ok()?;
    if read >= MAX_LINE_BYTES && !out.ends_with('\n') {
        // The cap was hit before a newline: the line is longer than we accept.
        return None;
    }
    Some(read)
}

fn split_target(target: &str) -> (String, BTreeMap<String, String>) {
    match target.split_once('?') {
        Some((path, query)) => (path.to_string(), parse_pairs(query)),
        None => (target.to_string(), BTreeMap::new()),
    }
}

fn authority(raw: &str) -> Option<String> {
    let rest = raw.split_once("://").map_or(raw, |(_, rest)| rest);
    let host_port = match rest.split('/').next()?.rsplit_once('@') {
        Some((_, after)) => after,
        None => rest.split('/').next()?,
    };
    // A bracketed IPv6 literal runs to the closing bracket; anything else to the
    // port separator. Splitting on ':' alone would reduce `[::1]:8200` to "[" and
    // make every IPv6 origin compare equal to every other (CVE-class bypass).
    let host = match host_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']')?.0,
        None => host_port.split(':').next()?,
    };
    if host.is_empty() {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

pub fn parse_pairs(raw: &str) -> BTreeMap<String, String> {
    raw.split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((url_decode(key), url_decode(value)))
        })
        .collect()
}

pub fn form_field(body: &str, name: &str) -> Option<String> {
    parse_pairs(body).remove(name)
}

pub fn form_field_values(body: &str, name: &str) -> Vec<String> {
    body.split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| url_decode(key) == name)
        .map(|(_, value)| url_decode(value))
        .collect()
}

fn url_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                } else {
                    out.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
    pub headers: Vec<(String, String)>,
}

impl std::fmt::Debug for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Headers carry `Set-Cookie`, so the values are redacted rather than printed.
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("content_type", &self.content_type)
            .field("body_len", &self.body.len())
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Response {
    pub fn json(status: u16, body: String) -> Self {
        Response {
            status,
            content_type: "application/json",
            body,
            headers: Vec::new(),
        }
    }

    pub fn html(body: impl Into<String>) -> Self {
        Response {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: body.into(),
            headers: vec![("Cache-Control".into(), "no-cache".into())],
        }
    }
    pub fn text(body: String) -> Self {
        Response {
            status: 200,
            content_type: "text/plain; charset=utf-8",
            body,
            headers: Vec::new(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        Response {
            status: 303,
            content_type: "text/plain; charset=utf-8",
            body: String::new(),
            headers: vec![("Location".into(), location.into())],
        }
    }

    #[must_use]
    pub fn with_cookie(mut self, cookie: String) -> Self {
        self.headers.push(("Set-Cookie".into(), cookie));
        self
    }

    pub fn html_error(status: u16, summary: &str, detail: &str) -> Self {
        Response::error(status, &format!("{summary} {detail}"))
    }

    pub fn server_error(error: impl std::fmt::Display) -> Self {
        Response::error(500, &error.to_string())
    }

    pub fn error(status: u16, message: &str) -> Self {
        let body = serde_json::json!({ "error": message });
        Response::json(status, body.to_string())
    }

    pub fn error_with_fields(
        status: u16,
        message: &str,
        fields: &std::collections::BTreeMap<String, String>,
    ) -> Self {
        let mut body = serde_json::json!({ "error": message });
        if !fields.is_empty() {
            body["fields"] = serde_json::json!(fields);
        }
        Response::json(status, body.to_string())
    }

    pub fn is_redirect(&self) -> bool {
        self.status == 303
    }
}
