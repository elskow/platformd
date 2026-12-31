use platform_hpl::Request;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const READ_DEADLINE: Duration = Duration::from_secs(5);
pub const DEFAULT_ACME_WEBROOT: &str = "/var/www/acme";
pub const DEFAULT_ACME_DIR: &str = "/etc/letsencrypt/live";
pub const DEFAULT_CERTBOT_CONFIG_DIR: &str = "/etc/letsencrypt";
pub const DEFAULT_CONSOLE_UPSTREAM: &str = "127.0.0.1:8200";
pub const DEFAULT_OPENSSL_BIN: &str = "openssl";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IngressMode {
    #[default]
    Tunnel,
    Public,
}

impl IngressMode {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "tunnel" => Ok(IngressMode::Tunnel),
            "public" => Ok(IngressMode::Public),
            other => Err(format!(
                "invalid --ingress-mode {other:?} (expected tunnel or public)"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TlsMode {
    #[default]
    Certbot,
    Wildcard,
    External,
}

impl TlsMode {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "certbot" => Ok(TlsMode::Certbot),
            "wildcard" => Ok(TlsMode::Wildcard),
            "external" => Ok(TlsMode::External),
            other => Err(format!(
                "invalid --tls-mode {other:?} (expected certbot, wildcard, or external)"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub socket: String,
    pub nginx_root: PathBuf,
    pub waking_root: PathBuf,
    pub reload: bool,
    pub ingress_mode: IngressMode,
    pub tls_mode: TlsMode,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub dns_suffix: Option<String>,
    pub acme_webroot: PathBuf,
    pub acme_email: Option<String>,
    pub acme_dir: PathBuf,
    pub certbot_config_dir: PathBuf,
    pub certbot_bin: PathBuf,
    pub openssl_bin: PathBuf,
    pub console_host: Option<String>,
    pub console_upstream: String,
    pub status_bind: Option<String>,
    pub pages_dir: Option<PathBuf>,
    pub branding_file: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            socket: platform_hpl::SOCKET_PATH.to_string(),
            nginx_root: PathBuf::from("/etc/nginx/platform"),
            waking_root: PathBuf::from(crate::nginx::bootstrap::WAKING_ROOT),
            reload: true,
            ingress_mode: IngressMode::Tunnel,
            tls_mode: TlsMode::Certbot,
            tls_cert: None,
            tls_key: None,
            dns_suffix: None,
            acme_webroot: PathBuf::from(DEFAULT_ACME_WEBROOT),
            acme_email: None,
            acme_dir: PathBuf::from(DEFAULT_ACME_DIR),
            certbot_config_dir: PathBuf::from(DEFAULT_CERTBOT_CONFIG_DIR),
            certbot_bin: PathBuf::from("certbot"),
            openssl_bin: PathBuf::from(DEFAULT_OPENSSL_BIN),
            console_host: None,
            console_upstream: DEFAULT_CONSOLE_UPSTREAM.to_string(),
            status_bind: None,
            pages_dir: None,
            branding_file: None,
        }
    }
}

fn take_value<'a>(
    flag: &str,
    arg: &'a str,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<Option<&'a str>, String> {
    if let Some(rest) = arg.strip_prefix(flag) {
        if let Some(value) = rest.strip_prefix('=') {
            if value.is_empty() {
                return Err(format!("{flag} requires a value"));
            }
            return Ok(Some(value));
        }
        if rest.is_empty() {
            let value = iter
                .next()
                .filter(|v| !v.is_empty() && !v.starts_with("--"))
                .ok_or_else(|| format!("{flag} requires a value"))?;
            return Ok(Some(value.as_str()));
        }
    }
    Ok(None)
}

impl Options {
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        let mut opts = Options::default();
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            if arg == "--no-reload" {
                opts.reload = false;
            } else if let Some(v) = take_value("--socket", arg, &mut iter)? {
                opts.socket = v.to_string();
            } else if let Some(v) = take_value("--nginx-root", arg, &mut iter)? {
                opts.nginx_root = PathBuf::from(v);
            } else if let Some(v) = take_value("--waking-root", arg, &mut iter)? {
                opts.waking_root = PathBuf::from(v);
            } else if let Some(v) = take_value("--ingress-mode", arg, &mut iter)? {
                opts.ingress_mode = IngressMode::parse(v)?;
            } else if let Some(v) = take_value("--tls-mode", arg, &mut iter)? {
                opts.tls_mode = TlsMode::parse(v)?;
            } else if let Some(v) = take_value("--tls-cert", arg, &mut iter)? {
                opts.tls_cert = Some(PathBuf::from(v));
            } else if let Some(v) = take_value("--tls-key", arg, &mut iter)? {
                opts.tls_key = Some(PathBuf::from(v));
            } else if let Some(v) = take_value("--dns-suffix", arg, &mut iter)? {
                opts.dns_suffix = Some(v.trim_matches('.').to_ascii_lowercase());
            } else if let Some(v) = take_value("--acme-webroot", arg, &mut iter)? {
                opts.acme_webroot = PathBuf::from(v);
            } else if let Some(v) = take_value("--acme-email", arg, &mut iter)? {
                opts.acme_email = Some(v.to_string());
            } else if let Some(v) = take_value("--acme-dir", arg, &mut iter)? {
                opts.acme_dir = PathBuf::from(v);
            } else if let Some(v) = take_value("--certbot-config-dir", arg, &mut iter)? {
                opts.certbot_config_dir = PathBuf::from(v);
            } else if let Some(v) = take_value("--certbot-bin", arg, &mut iter)? {
                opts.certbot_bin = PathBuf::from(v);
            } else if let Some(v) = take_value("--openssl-bin", arg, &mut iter)? {
                opts.openssl_bin = PathBuf::from(v);
            } else if let Some(v) = take_value("--console-host", arg, &mut iter)? {
                opts.console_host = Some(v.to_ascii_lowercase());
            } else if let Some(v) = take_value("--console-upstream", arg, &mut iter)? {
                opts.console_upstream = v.to_string();
            } else if let Some(v) = take_value("--status-bind", arg, &mut iter)? {
                opts.status_bind = Some(v.to_string());
            } else if let Some(v) = take_value("--pages-dir", arg, &mut iter)? {
                opts.pages_dir = Some(PathBuf::from(v));
            } else if let Some(v) = take_value("--branding-file", arg, &mut iter)? {
                opts.branding_file = Some(PathBuf::from(v));
            } else {
                return Err(format!("unknown argument: {arg}"));
            }
        }
        opts.validate()?;
        Ok(opts)
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some(host) = self.console_host.as_deref() {
            validate_hostname(host, "--console-host")?;
        }
        if let Some(suffix) = self.dns_suffix.as_deref() {
            validate_hostname(suffix, "--dns-suffix")?;
        }
        validate_host_port(&self.console_upstream, "--console-upstream")?;
        if let Some(bind) = self.status_bind.as_deref() {
            validate_host_port(bind, "--status-bind")?;
        }
        if self.tls_cert.is_some() != self.tls_key.is_some() {
            return Err("--tls-cert and --tls-key must be provided together".to_string());
        }
        if self.tls_mode == TlsMode::Wildcard
            && (self.tls_cert.is_none() || self.tls_key.is_none() || self.dns_suffix.is_none())
        {
            return Err(
                "--tls-mode wildcard requires --tls-cert, --tls-key, and --dns-suffix".to_string(),
            );
        }
        let paths: [(&str, &str); 8] = [
            ("--socket", self.socket.as_str()),
            ("--nginx-root", self.nginx_root.to_str().unwrap_or("")),
            ("--waking-root", self.waking_root.to_str().unwrap_or("")),
            ("--acme-webroot", self.acme_webroot.to_str().unwrap_or("")),
            ("--acme-dir", self.acme_dir.to_str().unwrap_or("")),
            (
                "--certbot-config-dir",
                self.certbot_config_dir.to_str().unwrap_or(""),
            ),
            ("--certbot-bin", self.certbot_bin.to_str().unwrap_or("")),
            ("--openssl-bin", self.openssl_bin.to_str().unwrap_or("")),
        ];
        for (flag, raw) in paths {
            crate::nginx::validate_directive_path(std::path::Path::new(raw))
                .map_err(|e| format!("invalid {flag}: {e}"))?;
        }
        for (flag, path) in [
            ("--tls-cert", self.tls_cert.as_deref()),
            ("--tls-key", self.tls_key.as_deref()),
            ("--pages-dir", self.pages_dir.as_deref()),
            ("--branding-file", self.branding_file.as_deref()),
        ] {
            if let Some(path) = path {
                crate::nginx::validate_directive_path(path)
                    .map_err(|e| format!("invalid {flag}: {e}"))?;
            }
        }
        Ok(())
    }
}

fn validate_hostname(raw: &str, flag: &str) -> Result<(), String> {
    let name = raw.strip_suffix('.').unwrap_or(raw);
    if name.is_empty() || name.len() > 253 || raw.starts_with('.') || raw.contains("..") {
        return Err(format!("invalid {flag}: {raw:?}"));
    }
    for label in name.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(format!("invalid {flag}: {raw:?}"));
        }
    }
    Ok(())
}

fn validate_host_port(raw: &str, flag: &str) -> Result<(), String> {
    let (host, port) = if let Some(rest) = raw.strip_prefix('[') {
        let Some((host, port)) = rest.split_once("]:") else {
            return Err(format!("invalid {flag}: {raw:?}"));
        };
        if host.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(format!("invalid {flag}: {raw:?}"));
        }
        (host, port)
    } else {
        let Some((host, port)) = raw.rsplit_once(':') else {
            return Err(format!("invalid {flag}: {raw:?}"));
        };
        if host.is_empty() || host.contains(':') {
            return Err(format!("invalid {flag}: {raw:?}"));
        }
        if host.parse::<std::net::Ipv4Addr>().is_err() {
            validate_hostname(host, flag)?;
        }
        (host, port)
    };
    let port: u16 = port
        .parse()
        .map_err(|_| format!("invalid {flag}: {raw:?}"))?;
    if host.is_empty() || port == 0 {
        return Err(format!("invalid {flag}: {raw:?}"));
    }
    Ok(())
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
