use crate::context::Api;
use crate::runtime::metrics::{
    parse_nginx_status, Nginx, NGINX_REQUEST, NGINX_RESPONSE_LIMIT, NGINX_TIMEOUT,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(60);

pub(super) fn spawn(api: Arc<Api>) {
    tokio::spawn(async move {
        let mut shutdown = api.subscribe_shutdown();
        if *shutdown.borrow() {
            return;
        }
        let mut backoff = SAMPLE_INTERVAL;
        loop {
            let address = api.nginx_status();
            let value = tokio::time::timeout(NGINX_TIMEOUT, fetch(&address))
                .await
                .ok()
                .flatten();
            if let Ok(mut last) = api.nginx_last.write() {
                *last = value;
            }
            let delay = if value.is_some() {
                backoff = SAMPLE_INTERVAL;
                SAMPLE_INTERVAL
            } else {
                backoff = backoff.saturating_mul(2).min(MAX_BACKOFF);
                backoff
            };
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    });
}

async fn fetch(address: &str) -> Option<Nginx> {
    let mut stream = tokio::net::TcpStream::connect(address).await.ok()?;
    let _ = stream.set_nodelay(true);
    stream.write_all(NGINX_REQUEST).await.ok()?;
    let mut raw = Vec::with_capacity(512);
    let mut chunk = [0_u8; 512];
    let header_end = loop {
        if raw.len() > NGINX_RESPONSE_LIMIT {
            return None;
        }
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        raw.extend_from_slice(&chunk[..read]);
    };
    let header = std::str::from_utf8(&raw[..header_end]).ok()?;
    let mut lines = header.split("\r\n");
    let mut status = lines.next()?.split_whitespace();
    status.next()?;
    if status.next()? != "200" {
        return None;
    }
    let mut content_length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse::<usize>().ok();
        }
    }
    let body_start = header_end + 4;
    let body = if let Some(length) = content_length {
        if length > NGINX_RESPONSE_LIMIT {
            return None;
        }
        let mut body = raw[body_start..].to_vec();
        while body.len() < length {
            let read = stream.read(&mut chunk).await.ok()?;
            if read == 0 {
                return None;
            }
            body.extend_from_slice(&chunk[..read]);
        }
        if body.len() != length {
            return None;
        }
        body
    } else {
        let mut body = raw[body_start..].to_vec();
        if body.len() > NGINX_RESPONSE_LIMIT {
            return None;
        }
        loop {
            let read = stream.read(&mut chunk).await.ok()?;
            if read == 0 {
                break;
            }
            if body.len() + read > NGINX_RESPONSE_LIMIT {
                return None;
            }
            body.extend_from_slice(&chunk[..read]);
        }
        body
    };
    parse_nginx_status(std::str::from_utf8(&body).ok()?)
}
