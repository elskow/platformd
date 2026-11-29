use crate::context::Api;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub mod protocol;

pub use protocol::{Request, Response, MAX_BODY_BYTES};

pub type Router = std::sync::Arc<dyn Fn(&Request, &Api) -> Response + Send + Sync>;

pub fn router(f: fn(&Request, &Api) -> Response) -> Router {
    std::sync::Arc::new(f)
}

pub fn serve(api: Arc<Api>, route: Router) -> std::io::Result<()> {
    let listener = TcpListener::bind(&api.config.paths.api_bind)?;
    listener.set_nonblocking(true)?;
    accept_loop(listener, api, route)
}

pub fn serve_once(listener: TcpListener, api: Arc<Api>, route: Router) -> std::io::Result<()> {
    listener.set_nonblocking(false)?;
    if let Ok(stream) = listener.accept() {
        respond(stream.0, &api, &route)?;
    }
    Ok(())
}

fn accept_loop(listener: TcpListener, api: Arc<Api>, route: Router) -> std::io::Result<()> {
    for incoming in listener.incoming() {
        if api.shutdown.load(Ordering::Relaxed) {
            break;
        }
        match incoming {
            Ok(stream) => {
                let api = api.clone();
                let route = route.clone();
                std::thread::spawn(move || {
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
    Ok(())
}

fn respond(mut stream: TcpStream, api: &Api, route: &Router) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let request = match Request::read(&mut stream) {
        Some(request) => request,
        None => return Ok(()),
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
            head.push_str(&format!(
                "{}: {}\r\n",
                header_value(name),
                header_value(value)
            ));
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
