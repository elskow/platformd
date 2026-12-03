use platform_domain::Request;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

#[derive(Debug)]
pub struct Options {
    pub socket: String,
    pub nginx_root: std::path::PathBuf,
    pub waking_root: std::path::PathBuf,
    pub reload: bool,
}

impl Options {
    pub fn from_args(args: &[String]) -> Self {
        Options {
            socket: flag(args, "--socket")
                .unwrap_or(platform_domain::hpl::SOCKET_PATH)
                .to_string(),
            nginx_root: flag(args, "--nginx-root")
                .map_or_else(|| "/etc/nginx/platform".into(), std::path::PathBuf::from),
            waking_root: flag(args, "--waking-root").map_or_else(
                || crate::nginx::bootstrap::WAKING_ROOT.into(),
                std::path::PathBuf::from,
            ),
            reload: !args.iter().any(|arg| arg == "--no-reload"),
        }
    }
}

pub fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

pub fn bind(path: &str) -> Result<std::os::unix::net::UnixListener, String> {
    let listener = match std::os::unix::net::UnixListener::bind(path) {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            if std::os::unix::net::UnixStream::connect(path).is_ok() {
                return Err(format!("{path} is already served by another process"));
            }
            std::fs::remove_file(path).map_err(|e| format!("{path}: {e}"))?;
            std::os::unix::net::UnixListener::bind(path)
                .map_err(|e| format!("cannot bind {path}: {e}"))?
        }
        Err(e) => return Err(format!("cannot bind {path}: {e}")),
    };
    expose_to_platform_uid(path)?;
    Ok(listener)
}

fn expose_to_platform_uid(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mode = std::fs::Permissions::from_mode(0o660);
    std::fs::set_permissions(path, mode).map_err(|e| format!("{path}: {e}"))?;

    let Some(gid) = platform_gid() else {
        return Ok(());
    };
    let c_path = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    // SAFETY: `chown` reads a NUL-terminated C string; `c_path` owns one for this
    // call, and `gid` comes from `PLATFORM_APPS_GID`. `u32::MAX` means "leave the
    // owner unchanged", so only the group is set.
    let result = unsafe { chown(c_path.as_ptr(), u32::MAX, gid) };
    if result != 0 {
        return Err(format!(
            "chown {path} to gid {gid}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn platform_gid() -> Option<u32> {
    std::env::var(crate::security::APPS_GID_ENV)
        .ok()
        .and_then(|gid| gid.parse().ok())
}

extern "C" {
    fn chown(path: *const std::ffi::c_char, uid: u32, gid: u32) -> i32;
}

pub fn read_request(stream: &UnixStream, limit: usize) -> Result<String, String> {
    let mut reader = BufReader::new(stream);
    let mut raw = String::new();
    loop {
        let mut line = String::new();
        // Bound the read itself: checking `raw.len()` after `read_line` returns lets
        // a single newline-free line grow the buffer to whatever the peer sends.
        let remaining = limit.saturating_sub(raw.len());
        let cap = u64::try_from(remaining).unwrap_or(u64::MAX);
        let read = reader
            .by_ref()
            .take(cap)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        let complete = line.ends_with('\n');
        raw.push_str(&line);
        // Hitting the cap without a newline means the line is longer than we accept.
        let filled_cap = u64::try_from(read).unwrap_or(u64::MAX) >= cap;
        if raw.len() > limit || (!complete && filled_cap) {
            return Err(format!("request exceeds {limit} bytes"));
        }
        if raw.ends_with("\n\n") {
            break;
        }
    }
    Ok(raw)
}

pub fn write_response(
    stream: &UnixStream,
    response: &platform_domain::Response,
) -> Result<(), String> {
    let mut stream = stream;
    stream
        .write_all(response.encode().as_bytes())
        .map_err(|e| e.to_string())
}

pub fn parse(raw: &str) -> Result<Request, String> {
    Request::decode(raw).map_err(|e| e.to_string())
}
