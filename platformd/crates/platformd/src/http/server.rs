use crate::api::Api;
use crate::http::router;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub const MAX_BODY_BYTES: usize = 16 * 1024;

pub fn serve(api: Arc<Api>) -> std::io::Result<()> {
    let listener = TcpListener::bind(&api.config.paths.api_bind)?;
    listener.set_nonblocking(true)?;

    for incoming in listener.incoming() {
        if api.shutdown.load(Ordering::Relaxed) {
            break;
        }
        match incoming {
            Ok(stream) => {
                let api = api.clone();
                std::thread::spawn(move || {
                    if let Err(e) = respond(stream, &api) {
                        eprintln!("platformd api: {e}");
                    }
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => eprintln!("platformd api: {e}"),
        }
    }
    Ok(())
}

fn respond(mut stream: TcpStream, api: &Api) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let request = match Request::read(&mut stream) {
        Some(request) => request,
        None => return Ok(()),
    };
    router::route(&request, api).write(&mut stream)
}

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub body: String,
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

    fn read(stream: &mut TcpStream) -> Option<Self> {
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
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).ok()? == 0 {
                break;
            }
            let header = header.trim_end();
            if header.is_empty() {
                break;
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
        let page = crate::api::pages::ErrorPage {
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

    pub fn error(status: u16, message: &str) -> Self {
        let body = serde_json::json!({ "error": message });
        Response::json(status, body.to_string())
    }

    pub fn is_redirect(&self) -> bool {
        self.status == 303
    }

    fn write(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let mut head = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nConnection: close\r\n",
            status = self.status,
            reason = reason(self.status),
            content_type = self.content_type,
            length = self.body.len()
        );
        for (name, value) in &self.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.write_all(self.body.as_bytes())?;
        stream.flush()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    }
}
