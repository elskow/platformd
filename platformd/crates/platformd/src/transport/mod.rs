use crate::context::Api;
use crate::runtime::policy::ApiPolicy;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub mod protocol;

pub use protocol::{ReadOutcome, Request, Response, MAX_BODY_BYTES};

pub type Router = std::sync::Arc<dyn Fn(&Request, &Api) -> Response + Send + Sync>;

/// One in-flight connection, released on drop. The counter is per server and
/// the claim is atomic, so the cap holds even if another accept loop appears.
struct Slot {
    live: Arc<AtomicUsize>,
}

impl Slot {
    fn acquire(live: &Arc<AtomicUsize>, max: std::num::NonZeroUsize) -> Option<Self> {
        live.try_update(Ordering::Relaxed, Ordering::Relaxed, |live| {
            (live < max.get()).then_some(live + 1)
        })
        .ok()
        .map(|_| Slot {
            live: Arc::clone(live),
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn serve(api: Arc<Api>, route: Router) -> std::io::Result<()> {
    let listener = TcpListener::bind(&api.config.paths.api_bind)?;
    let policy = api.config.policy.api;
    Server {
        listener,
        api,
        route,
        policy,
        live: Arc::new(AtomicUsize::new(0)),
    }
    .accept_loop();
    Ok(())
}

pub fn serve_once(listener: TcpListener, api: Arc<Api>, route: Router) -> std::io::Result<()> {
    listener.set_nonblocking(false)?;
    let policy = api.config.policy.api;
    Server {
        listener,
        api,
        route,
        policy,
        live: Arc::new(AtomicUsize::new(0)),
    }
    .respond_once()
}

struct Server {
    listener: TcpListener,
    api: Arc<Api>,
    route: Router,
    policy: ApiPolicy,
    live: Arc<AtomicUsize>,
}

impl Server {
    fn accept_loop(&self) {
        // A blocking accept: an idle server costs no wakeups. The process exits
        // through `shutdown`, which drops this thread with it.
        for incoming in self.listener.incoming() {
            if self.api.shutdown.load(Ordering::Relaxed) {
                break;
            }
            match incoming {
                Ok(mut stream) => {
                    let Some(slot) = Slot::acquire(&self.live, self.policy.max_connections) else {
                        // Read the buffered head first: closing a socket with
                        // unread data sends RST, which clients report as a reset.
                        Self::drain_head(&mut stream, self.policy.shed_drain_bytes);
                        let _ = Response::error(503, "too many connections").write(&mut stream);
                        continue;
                    };
                    let api = Arc::clone(&self.api);
                    let route = Arc::clone(&self.route);
                    std::thread::spawn(move || {
                        // `slot` is dropped with the thread, including on a panic in
                        // the router; a leaked slot would wedge the server at the cap.
                        let _slot = slot;
                        if let Err(e) = respond(stream, &api, &route) {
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
    }

    fn drain_head(stream: &mut TcpStream, budget: std::num::NonZeroUsize) {
        // Never wait on the client: the accept loop is one thread, and a slow
        // shed connection must not stall every other connection.
        let _ = stream.set_nonblocking(true);
        let mut buf = [0u8; 1024];
        let mut tail = [0u8; 4];
        let mut drained = 0usize;
        while drained < budget.get() {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    drained += n;
                    for &byte in &buf[..n] {
                        tail = [tail[1], tail[2], tail[3], byte];
                        if tail == *b"\r\n\r\n" {
                            return;
                        }
                    }
                }
            }
        }
    }

    fn respond_once(&self) -> std::io::Result<()> {
        if let Ok(stream) = self.listener.accept() {
            respond(stream.0, &self.api, &self.route)?;
        }
        Ok(())
    }
}

fn respond(mut stream: TcpStream, api: &Api, route: &Router) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let request = match Request::read(&mut stream) {
        ReadOutcome::Request(request) => request,
        ReadOutcome::TooLarge => {
            return Response::error(413, "request body too large").write(&mut stream)
        }
        ReadOutcome::Malformed | ReadOutcome::Empty => return Ok(()),
    };
    route(&request, api).write(&mut stream)
}

impl Response {
    fn write(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let mut head = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nConnection: close\r\n",
            status = self.status,
            reason = reason(self.status),
            content_type = self.content_type,
            length = self.body.len()
        );
        for (name, value) in &self.headers {
            let _ = write!(head, "{}: {}\r\n", header_value(name), header_value(value));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.write_all(self.body.as_bytes())?;
        stream.flush()
    }
}

fn header_value(value: &str) -> std::borrow::Cow<'_, str> {
    if value
        .bytes()
        .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0)
    {
        std::borrow::Cow::Owned(value.replace(['\r', '\n', '\0'], ""))
    } else {
        std::borrow::Cow::Borrowed(value)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_value_strips_crlf_and_nul() {
        assert_eq!(header_value("plain"), "plain");
        assert!(matches!(
            header_value("plain"),
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(header_value("a\r\nB: c"), "aB: c");
        assert_eq!(header_value("a\0b"), "ab");
    }
}
