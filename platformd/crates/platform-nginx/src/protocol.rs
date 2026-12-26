use platform_hpl::Request;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

const READ_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Options {
    pub socket: String,
    pub nginx_root: std::path::PathBuf,
    pub waking_root: std::path::PathBuf,
    pub reload: bool,
}

impl Options {
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        let mut socket = platform_hpl::SOCKET_PATH.to_string();
        let mut nginx_root = std::path::PathBuf::from("/etc/nginx/platform");
        let mut waking_root = std::path::PathBuf::from(crate::nginx::bootstrap::WAKING_ROOT);
        let mut reload = true;

        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            if let Some(value) = arg.strip_prefix("--socket=") {
                if value.is_empty() {
                    return Err("--socket requires a value".to_string());
                }
                socket = value.to_string();
            } else if arg == "--socket" {
                let value = iter
                    .next()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| "--socket requires a value".to_string())?;
                socket.clone_from(value);
            } else if let Some(value) = arg.strip_prefix("--nginx-root=") {
                if value.is_empty() {
                    return Err("--nginx-root requires a value".to_string());
                }
                nginx_root = std::path::PathBuf::from(value);
            } else if arg == "--nginx-root" {
                let value = iter
                    .next()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| "--nginx-root requires a value".to_string())?;
                nginx_root = std::path::PathBuf::from(value);
            } else if let Some(value) = arg.strip_prefix("--waking-root=") {
                if value.is_empty() {
                    return Err("--waking-root requires a value".to_string());
                }
                waking_root = std::path::PathBuf::from(value);
            } else if arg == "--waking-root" {
                let value = iter
                    .next()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| "--waking-root requires a value".to_string())?;
                waking_root = std::path::PathBuf::from(value);
            } else if arg == "--no-reload" {
                reload = false;
            } else {
                return Err(format!("unknown argument: {arg}"));
            }
        }

        Ok(Options {
            socket,
            nginx_root,
            waking_root,
            reload,
        })
    }
}

pub fn bind(path: &str) -> Result<std::os::unix::net::UnixListener, String> {
    use std::os::unix::fs::FileTypeExt;

    let listener = match std::os::unix::net::UnixListener::bind(path) {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            let meta = std::fs::symlink_metadata(path).map_err(|err| format!("{path}: {err}"))?;
            if !meta.file_type().is_socket() {
                return Err(format!("{path} exists and is not a Unix socket"));
            }
            match UnixStream::connect(path) {
                Ok(_) => return Err(format!("{path} is already served by another process")),
                Err(err)
                    if matches!(
                        err.kind(),
                        std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
                    ) =>
                {
                    std::fs::remove_file(path).map_err(|err| format!("{path}: {err}"))?;
                    std::os::unix::net::UnixListener::bind(path)
                        .map_err(|err| format!("cannot bind {path}: {err}"))?
                }
                Err(err) => {
                    return Err(format!("{path} cannot be probed safely: {err}"));
                }
            }
        }
        Err(e) => return Err(format!("cannot bind {path}: {e}")),
    };
    expose_to_platform_uid(path)?;
    Ok(listener)
}

fn expose_to_platform_uid(path: &str) -> Result<(), String> {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};

    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if !meta.file_type().is_socket() {
        return Err(format!("{path} is not a Unix socket"));
    }
    let mode = std::fs::Permissions::from_mode(0o660);
    std::fs::set_permissions(path, mode).map_err(|e| format!("{path}: {e}"))?;

    let Some(gid) = platform_gid()? else {
        return Ok(());
    };
    let c_path = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    // SAFETY: `lchown` reads a NUL-terminated C string without following symlinks;
    // `c_path` owns one for this call, and `gid` comes from `PLATFORM_APPS_GID`.
    // `u32::MAX` means "leave the owner unchanged", so only the group is set.
    let result = unsafe { lchown(c_path.as_ptr(), u32::MAX, gid) };
    if result != 0 {
        return Err(format!(
            "lchown {path} to gid {gid}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

pub fn platform_gid() -> Result<Option<u32>, String> {
    match std::env::var(crate::security::APPS_GID_ENV) {
        Ok(raw) => raw.parse::<u32>().map(Some).map_err(|_| {
            format!(
                "{}={raw:?} is not a valid gid",
                crate::security::APPS_GID_ENV
            )
        }),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(err) => Err(format!("{}: {err}", crate::security::APPS_GID_ENV)),
    }
}

extern "C" {
    fn lchown(path: *const std::ffi::c_char, uid: u32, gid: u32) -> i32;
}

pub fn read_request(stream: &UnixStream, limit: usize) -> Result<String, String> {
    let deadline = Instant::now() + READ_DEADLINE;
    let _ = stream.set_read_timeout(Some(READ_DEADLINE));
    let mut reader = BufReader::new(stream);
    let mut raw = String::new();
    loop {
        if raw.len() >= limit {
            return Err(format!("request exceeds {limit} bytes"));
        }
        let Some(remaining_time) = deadline.checked_duration_since(Instant::now()) else {
            return Err("request read timed out".to_string());
        };
        if remaining_time.is_zero() {
            return Err("request read timed out".to_string());
        }
        let _ = stream.set_read_timeout(Some(remaining_time));

        let mut line = String::new();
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

        let filled_cap = u64::try_from(read).unwrap_or(u64::MAX) >= cap;
        if raw.len() > limit || (!complete && filled_cap) {
            return Err(format!("request exceeds {limit} bytes"));
        }
        if raw.ends_with("\n\n") {
            return Ok(raw);
        }
    }
    if raw.is_empty() {
        return Err("empty request".to_string());
    }
    Err("unterminated request".to_string())
}

pub fn write_response(
    stream: &UnixStream,
    response: &platform_hpl::Response,
) -> Result<(), String> {
    let mut stream = stream;
    stream
        .write_all(response.encode().as_bytes())
        .map_err(|e| e.to_string())
}

pub fn parse(raw: &str) -> Result<Request, String> {
    Request::decode(raw).map_err(|e| e.to_string())
}
