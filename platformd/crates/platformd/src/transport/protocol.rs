use bytes::Bytes;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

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

pub trait RequestInfo {
    fn method_str(&self) -> &str;
    fn path_str(&self) -> &str;
    fn cookie_value(&self, name: &str) -> Option<&str>;
    fn query_value_cow(&self, name: &str) -> Option<Cow<'_, str>>;
    fn form_value_cow(&self, _name: &str) -> Option<Cow<'_, str>> {
        None
    }
}

impl RequestInfo for Request {
    fn method_str(&self) -> &str {
        &self.method
    }

    fn path_str(&self) -> &str {
        &self.path
    }

    fn cookie_value(&self, name: &str) -> Option<&str> {
        crate::auth::parse_cookie_value(self.header("cookie"), name)
    }

    fn query_value_cow(&self, name: &str) -> Option<Cow<'_, str>> {
        Request::query_value(self, name).map(Cow::Borrowed)
    }

    fn form_value_cow(&self, name: &str) -> Option<Cow<'_, str>> {
        Request::form(self, name).map(Cow::Owned)
    }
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
        self.cookie_value(name).map(str::to_owned)
    }

    pub fn cookie_value(&self, name: &str) -> Option<&str> {
        crate::auth::parse_cookie_value(self.header("cookie"), name)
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

pub fn query_value_cow<'a>(raw: &'a str, name: &str) -> Option<Cow<'a, str>> {
    let mut found = None;
    for pair in raw.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if url_decode_cow(key).as_ref() == name {
            found = Some(url_decode_cow(value));
        }
    }
    found
}

pub fn form_field(body: &str, name: &str) -> Option<String> {
    let mut found = None;
    for (key, value) in body.split('&').filter_map(|pair| pair.split_once('=')) {
        if url_decode_cow(key).as_ref() == name {
            found = Some(url_decode(value));
        }
    }
    found
}

pub fn form_field_values(body: &str, name: &str) -> Vec<String> {
    body.split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| url_decode_cow(key).as_ref() == name)
        .map(|(_, value)| url_decode(value))
        .collect()
}

fn url_decode(raw: &str) -> String {
    url_decode_cow(raw).into_owned()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn url_decode_cow(raw: &str) -> std::borrow::Cow<'_, str> {
    if !raw
        .as_bytes()
        .iter()
        .any(|&byte| byte == b'%' || byte == b'+')
    {
        return std::borrow::Cow::Borrowed(raw);
    }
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
                let high = hex_digit(bytes[index + 1]);
                let low = hex_digit(bytes[index + 2]);
                if let (Some(high), Some(low)) = (high, low) {
                    out.push((high << 4) | low);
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
    match String::from_utf8(out) {
        Ok(decoded) => std::borrow::Cow::Owned(decoded),
        Err(error) => {
            std::borrow::Cow::Owned(String::from_utf8_lossy(error.as_bytes()).into_owned())
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ResponseBody {
    #[default]
    Empty,
    Static(&'static str),
    Owned(String),
    Shared(Arc<str>),
}

impl ResponseBody {
    pub fn as_str(&self) -> &str {
        match self {
            ResponseBody::Empty => "",
            ResponseBody::Static(text) => text,
            ResponseBody::Owned(text) => text,
            ResponseBody::Shared(text) => text,
        }
    }

    pub fn len(&self) -> usize {
        self.as_str().len()
    }

    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }

    pub(crate) fn into_bytes(self) -> Bytes {
        match self {
            ResponseBody::Empty => Bytes::new(),
            ResponseBody::Static(text) => Bytes::from_static(text.as_bytes()),
            ResponseBody::Owned(text) => Bytes::from(text),
            ResponseBody::Shared(text) => Bytes::from_owner(SharedString(text)),
        }
    }
}

struct SharedString(Arc<str>);

impl AsRef<[u8]> for SharedString {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl std::ops::Deref for ResponseBody {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl AsRef<str> for ResponseBody {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for ResponseBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&'static str> for ResponseBody {
    fn from(text: &'static str) -> Self {
        ResponseBody::Static(text)
    }
}

impl From<String> for ResponseBody {
    fn from(text: String) -> Self {
        ResponseBody::Owned(text)
    }
}

impl From<Arc<str>> for ResponseBody {
    fn from(text: Arc<str>) -> Self {
        ResponseBody::Shared(text)
    }
}

impl From<Cow<'static, str>> for ResponseBody {
    fn from(text: Cow<'static, str>) -> Self {
        match text {
            Cow::Borrowed(text) => ResponseBody::Static(text),
            Cow::Owned(text) => ResponseBody::Owned(text),
        }
    }
}

impl PartialEq<str> for ResponseBody {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for ResponseBody {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for ResponseBody {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: ResponseBody,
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
        Response::json_body(status, ResponseBody::Owned(body))
    }

    pub fn json_shared(status: u16, body: Arc<str>) -> Self {
        Response::json_body(status, ResponseBody::Shared(body))
    }

    fn json_body(status: u16, body: ResponseBody) -> Self {
        Response {
            status,
            content_type: "application/json",
            body,
            headers: Vec::new(),
        }
    }

    pub fn html(body: impl Into<ResponseBody>) -> Self {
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
            body: ResponseBody::Owned(body),
            headers: Vec::new(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        Response {
            status: 303,
            content_type: "text/plain; charset=utf-8",
            body: ResponseBody::Static(""),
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
        #[derive(serde::Serialize)]
        struct ErrorBody<'a> {
            error: &'a str,
        }
        let body = serde_json::to_string(&ErrorBody { error: message })
            .unwrap_or_else(|_| "{\"error\":\"internal error\"}".to_owned());
        Response::json(status, body)
    }

    pub fn error_with_fields(
        status: u16,
        message: &str,
        fields: &BTreeMap<String, String>,
    ) -> Self {
        #[derive(serde::Serialize)]
        struct ErrorFieldsBody<'a> {
            error: &'a str,
            fields: &'a BTreeMap<String, String>,
        }
        if fields.is_empty() {
            return Response::error(status, message);
        }
        let body = serde_json::to_string(&ErrorFieldsBody {
            error: message,
            fields,
        })
        .unwrap_or_else(|_| "{\"error\":\"internal error\"}".to_owned());
        Response::json(status, body)
    }

    pub fn is_redirect(&self) -> bool {
        self.status == 303
    }
}
