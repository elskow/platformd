use platform_domain::{Host, Name, Port, Route};
use std::collections::BTreeSet;
use std::fmt::Write;

pub const PROTOCOL: &str = "HPL/1";
pub const SOCKET_PATH: &str = "/run/platform/nginx.sock";
pub const MAX_ROUTES: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Apply { generation: u64, routes: Vec<Route> },
    Ping,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Response {
    Applied,
    Pong,
    Error { message: String },
}

impl Request {
    pub fn encode(&self) -> Result<String, EncodeError> {
        match self {
            Request::Ping => Ok(format!("{PROTOCOL} PING\n\n")),
            Request::Apply { generation, routes } => {
                if *generation == 0 {
                    return Err(EncodeError::ZeroGeneration);
                }
                if routes.len() > MAX_ROUTES {
                    return Err(EncodeError::TooManyRoutes(routes.len()));
                }
                let mut out = format!("{PROTOCOL} APPLY {generation}\n");
                for route in routes {
                    writeln!(out, "{} {} {}", route.name, route.host, route.port.get())
                        .expect("writing to a String cannot fail");
                }
                out.push('\n');
                Ok(out)
            }
        }
    }

    pub fn decode(raw: &str) -> Result<Self, DecodeError> {
        if raw.is_empty() {
            return Err(DecodeError::Empty);
        }
        let body = raw.strip_suffix("\n\n").ok_or(DecodeError::Unterminated)?;
        if body.contains("\n\n") {
            return Err(DecodeError::Unterminated);
        }
        let mut lines = body.lines();
        let head = lines.next().ok_or(DecodeError::Empty)?;
        let mut head = head.split_whitespace();
        let protocol = head.next().unwrap_or_default();
        if protocol != PROTOCOL {
            return Err(DecodeError::Protocol(protocol.to_string()));
        }
        match head.next().unwrap_or_default() {
            "PING" => {
                if head.next().is_some() {
                    return Err(DecodeError::ExtraToken("PING".to_string()));
                }
                if lines.any(|line| !line.trim().is_empty()) {
                    return Err(DecodeError::UnexpectedBody("PING".to_string()));
                }
                Ok(Request::Ping)
            }
            "APPLY" => {
                let generation: u64 = head
                    .next()
                    .ok_or(DecodeError::MissingGeneration)?
                    .parse()
                    .map_err(|_| DecodeError::BadGeneration)?;
                if generation == 0 {
                    return Err(DecodeError::ZeroGeneration);
                }
                if head.next().is_some() {
                    return Err(DecodeError::ExtraToken("APPLY".to_string()));
                }
                let mut routes = Vec::new();
                let mut seen_names = BTreeSet::new();
                let mut seen_hosts = BTreeSet::new();
                for line in lines {
                    if line.trim().is_empty() {
                        continue;
                    }
                    if routes.len() >= MAX_ROUTES {
                        return Err(DecodeError::TooManyRoutes(MAX_ROUTES + 1));
                    }
                    let route = parse_route(line)?;
                    if !seen_names.insert(route.name.as_str().to_string()) {
                        return Err(DecodeError::DuplicateRouteName(route.name.to_string()));
                    }
                    if !seen_hosts.insert(route.host.to_string()) {
                        return Err(DecodeError::DuplicateRouteHost(route.host.to_string()));
                    }
                    routes.push(route);
                }
                Ok(Request::Apply { generation, routes })
            }
            other => Err(DecodeError::Verb(other.to_string())),
        }
    }
}

fn parse_route(line: &str) -> Result<Route, DecodeError> {
    let mut fields = line.split_whitespace();
    let bad = || DecodeError::Route(line.to_string());
    let name = fields.next().ok_or_else(bad)?;
    let host = fields.next().ok_or_else(bad)?;
    let port = fields.next().ok_or_else(bad)?;
    if fields.next().is_some() {
        return Err(bad());
    }
    Ok(Route {
        name: Name::new(name).map_err(|_| bad())?,
        host: Host::new(host).map_err(|_| bad())?,
        port: Port::new(port.parse().map_err(|_| bad())?).map_err(|_| bad())?,
    })
}

impl Response {
    pub fn encode(&self) -> String {
        match self {
            Response::Applied => format!("{PROTOCOL} OK\n\n"),
            Response::Pong => format!("{PROTOCOL} PONG\n\n"),
            Response::Error { message } => {
                let mut safe = String::with_capacity(message.len());
                let mut pending_space = false;
                for c in message.chars() {
                    if c.is_ascii_graphic() {
                        if pending_space && !safe.is_empty() {
                            safe.push(' ');
                        }
                        pending_space = false;
                        safe.push(c);
                    } else {
                        pending_space = true;
                    }
                }
                format!("{PROTOCOL} ERR {safe}\n\n")
            }
        }
    }

    pub fn decode(raw: &str) -> Result<Self, DecodeError> {
        if raw.is_empty() {
            return Err(DecodeError::Empty);
        }
        let body = raw.strip_suffix("\n\n").ok_or(DecodeError::Unterminated)?;
        if body.contains('\n') {
            return Err(DecodeError::UnexpectedBody("response".to_string()));
        }
        let mut head = body.split_whitespace();
        let protocol = head.next().unwrap_or_default();
        if protocol != PROTOCOL {
            return Err(DecodeError::Protocol(protocol.to_string()));
        }
        match head.next().unwrap_or_default() {
            "OK" => {
                if head.next().is_some() {
                    return Err(DecodeError::ExtraToken("OK".to_string()));
                }
                Ok(Response::Applied)
            }
            "PONG" => {
                if head.next().is_some() {
                    return Err(DecodeError::ExtraToken("PONG".to_string()));
                }
                Ok(Response::Pong)
            }
            "ERR" => Ok(Response::Error {
                message: head.collect::<Vec<_>>().join(" "),
            }),
            other => Err(DecodeError::Status(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EncodeError {
    #[error("generation must be >= 1")]
    ZeroGeneration,
    #[error("{0} routes exceed the {MAX_ROUTES} limit")]
    TooManyRoutes(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("empty message")]
    Empty,
    #[error("message is missing trailing blank line")]
    Unterminated,
    #[error("unknown protocol {0:?}")]
    Protocol(String),
    #[error("unknown verb {0:?}")]
    Verb(String),
    #[error("unknown status {0:?}")]
    Status(String),
    #[error("unexpected extra token after {0}")]
    ExtraToken(String),
    #[error("unexpected body lines for {0}")]
    UnexpectedBody(String),
    #[error("APPLY without generation")]
    MissingGeneration,
    #[error("generation is not a number")]
    BadGeneration,
    #[error("generation must be >= 1")]
    ZeroGeneration,
    #[error("malformed route line {0:?}")]
    Route(String),
    #[error("duplicate route name {0:?}")]
    DuplicateRouteName(String),
    #[error("duplicate route host {0:?}")]
    DuplicateRouteHost(String),
    #[error("{0} routes exceed the {MAX_ROUTES} limit")]
    TooManyRoutes(usize),
}
