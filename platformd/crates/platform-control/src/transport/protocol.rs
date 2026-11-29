use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpStream;

pub const MAX_BODY_BYTES: usize = 16 * 1024;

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

    pub fn form(&self, name: &str) -> Option<String> {
        form_field(&self.body, name)
    }

    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        crate::auth::parse_cookie(self.header("cookie"), name)
    }

    pub fn read(stream: &mut TcpStream) -> Option<Self> {
        let mut reader = BufReader::new(&*stream);
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let mut parts = line.split_whitespace();
        let method = parts.next()?.to_string();
        let target = parts.next()?.to_string();
        let (path, query) = split_target(&target);

        let mut headers = BTreeMap::new();
        let mut header_count = 0usize;
        let mut header_bytes = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).ok()? == 0 {
                break;
            }
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            header_count += 1;
            header_bytes += header.len();
            if header_count > 100 || header_bytes > 32 * 1024 {
                return None;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
            }
        }

        let declared = headers
            .get("content-length")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let length = declared.min(MAX_BODY_BYTES);
        let mut raw = vec![0u8; length];
        if length > 0 {
            reader.read_exact(&mut raw).ok()?;
        }

        Some(Request {
            method,
            path,
            query,
            headers,
            body: String::from_utf8_lossy(&raw).into_owned(),
            client_ip: stream.peer_addr().ok().map(|addr| addr.ip()),
        })
    }
}

fn split_target(target: &str) -> (String, BTreeMap<String, String>) {
    match target.split_once('?') {
        Some((path, query)) => (path.to_string(), parse_pairs(query)),
        None => (target.to_string(), BTreeMap::new()),
    }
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
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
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

    pub fn with_cookie(mut self, cookie: String) -> Self {
        self.headers.push(("Set-Cookie".into(), cookie));
        self
    }

    pub fn html_error(status: u16, summary: &str, detail: &str) -> Self {
        let page = crate::views::ErrorPage {
            code: status,
            summary: summary.to_string(),
            detail: detail.to_string(),
            viewer: None,
            viewer_initial: String::new(),
            csrf: String::new(),
            active: "",
            can_administer: false,
            can_audit: false,
            can_operate: false,
        };
        use askama::Template;
        match page.render() {
            Ok(html) => Response {
                status,
                content_type: "text/html; charset=utf-8",
                body: html,
                headers: Vec::new(),
            },
            Err(_) => Response::json(status, serde_json::json!({ "error": summary }).to_string()),
        }
    }

    pub fn server_error(error: impl std::fmt::Display) -> Self {
        Response::error(500, &error.to_string())
    }

    pub fn error(status: u16, message: &str) -> Self {
        let body = serde_json::json!({ "error": message });
        Response::json(status, body.to_string())
    }

    pub fn is_redirect(&self) -> bool {
        self.status == 303
    }
}
