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

fn authority(raw: &str) -> Option<String> {
    let rest = raw.split_once("://").map_or(raw, |(_, rest)| rest);
    let host_port = match rest.split('/').next()?.rsplit_once('@') {
        Some((_, after)) => after,
        None => rest.split('/').next()?,
    };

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
