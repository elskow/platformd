use std::collections::BTreeMap;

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
        if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            let lowered = name.to_ascii_lowercase();
            self.headers.get(&lowered).map(String::as_str)
        } else {
            self.headers.get(name).map(String::as_str)
        }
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
        let Some(host_raw) = self.header("host") else {
            return false;
        };
        let Some(own) = parse_authority(host_raw, None) else {
            return false;
        };
        if let Some(origin) = self.header("origin") {
            return parse_origin(origin).is_some_and(|seen| seen == own);
        }
        if let Some(fetch_site) = self.header("sec-fetch-site") {
            if fetch_site.eq_ignore_ascii_case("same-origin")
                || fetch_site.eq_ignore_ascii_case("none")
            {
                return true;
            }
            return false;
        }
        if let Some(referer) = self.header("referer") {
            return parse_origin(referer).is_some_and(|seen| seen == own);
        }
        true
    }

    pub fn form_map(&self) -> BTreeMap<String, String> {
        parse_pairs(&self.body)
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
}

fn parse_origin(raw: &str) -> Option<(String, Option<u16>)> {
    let (scheme, rest) = raw.split_once("://")?;
    let default_port = match scheme.to_ascii_lowercase().as_str() {
        "http" => Some(80),
        "https" => Some(443),
        _ => return None,
    };
    parse_authority(rest, default_port)
}

fn parse_authority(raw: &str, default_port: Option<u16>) -> Option<(String, Option<u16>)> {
    let end = raw.find(['/', '?', '#']).unwrap_or(raw.len());
    let head = &raw[..end];
    let host_port = head.rsplit_once('@').map_or(head, |(_, after)| after);
    let (host, explicit_port) = if let Some(after_open) = host_port.strip_prefix('[') {
        let (ip, tail) = after_open.split_once(']')?;
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?.parse::<u16>().ok()?)
        };
        (ip, port)
    } else if let Some((name, port_str)) = host_port.split_once(':') {
        (name, Some(port_str.parse::<u16>().ok()?))
    } else {
        (host_port, None)
    };
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return None;
    }
    let normalized_port = match (explicit_port, default_port) {
        (Some(p), Some(def)) if p == def => None,
        (other, _) => other,
    };
    Some((host.to_ascii_lowercase(), normalized_port))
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
        fields: &BTreeMap<String, String>,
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
