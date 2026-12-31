use std::ffi::CStr;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinSize {
    pub cols: u16,
    pub rows: u16,
}

impl WinSize {
    pub fn clamped(cols: u16, rows: u16) -> Self {
        WinSize {
            cols: cols.clamp(20, 300),
            rows: rows.clamp(5, 120),
        }
    }
}

#[derive(Debug)]
pub struct PtyMaster(OwnedFd);

#[derive(Debug)]
pub struct PtySlave(OwnedFd);

pub fn open_pty(size: WinSize) -> io::Result<(PtyMaster, PtySlave)> {
    // SAFETY: `posix_openpt` takes only flag bits and returns a new fd or -1.
    let raw_master = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
    if raw_master < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw_master` is a freshly opened unique fd checked >= 0 above.
    let master = PtyMaster(unsafe { OwnedFd::from_raw_fd(raw_master) });

    // SAFETY: `master.0` is an open PTY master fd valid for the duration of this call.
    if unsafe { libc::grantpt(master.0.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `master.0` is an open PTY master fd valid for the duration of this call.
    if unsafe { libc::unlockpt(master.0.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }

    let slave_path = slave_name(&master)?;

    // SAFETY: `slave_path` is a valid NUL-terminated C string pointing to the unlocked PTY slave.
    let raw_slave = unsafe {
        libc::open(
            slave_path.as_ptr(),
            libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC,
        )
    };
    if raw_slave < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw_slave` is a freshly opened unique fd checked >= 0 above.
    let slave = PtySlave(unsafe { OwnedFd::from_raw_fd(raw_slave) });

    set_winsize(&master, size)?;
    Ok((master, slave))
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn slave_name(master: &PtyMaster) -> io::Result<std::ffi::CString> {
    let mut name_buf: [libc::c_char; 128] = [0; 128];
    // SAFETY: `name_buf` is a valid writable buffer of `name_buf.len()` bytes and `master.0` is open.
    let rc =
        unsafe { libc::ptsname_r(master.0.as_raw_fd(), name_buf.as_mut_ptr(), name_buf.len()) };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc));
    }
    // SAFETY: `ptsname_r` succeeded and guarantees a NUL-terminated path inside `name_buf`.
    Ok(unsafe { CStr::from_ptr(name_buf.as_ptr()) }.to_owned())
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn slave_name(master: &PtyMaster) -> io::Result<std::ffi::CString> {
    use std::sync::{Mutex, PoisonError};

    static PTSNAME_LOCK: Mutex<()> = Mutex::new(());
    let _guard = PTSNAME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: `ptsname` returns a NUL-terminated path owned by libc, or null on error.
    let path = unsafe { libc::ptsname(master.0.as_raw_fd()) };
    if path.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the returned pointer is non-null and valid while the libc lock above is held.
    Ok(unsafe { CStr::from_ptr(path) }.to_owned())
}

pub fn set_winsize(master: &PtyMaster, size: WinSize) -> io::Result<()> {
    let ws = libc::winsize {
        ws_row: size.rows,
        ws_col: size.cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: `master.0` is an open PTY master fd and `&ws` is a valid `libc::winsize` pointer.
    if unsafe { libc::ioctl(master.0.as_raw_fd(), libc::TIOCSWINSZ, &ws) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn try_clone_master(master: &PtyMaster) -> io::Result<std::fs::File> {
    master.0.try_clone().map(std::fs::File::from)
}

pub fn spawn_in_pty(command: &mut Command, slave: PtySlave) -> io::Result<Child> {
    let stdin_fd = slave.0.try_clone()?;
    let stdout_fd = slave.0.try_clone()?;
    let stderr_fd = slave.0;
    command
        .stdin(Stdio::from(stdin_fd))
        .stdout(Stdio::from(stdout_fd))
        .stderr(Stdio::from(stderr_fd));

    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "pre_exec requires both setsid and TIOCSCTTY in one async-signal-safe closure"
    )]
    // SAFETY: The `pre_exec` closure runs only async-signal-safe syscalls (`setsid` and `ioctl`)
    // without allocating or locking between fork and exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            #[cfg(target_vendor = "apple")]
            let _ = libc::ioctl(0, libc::TIOCSCTTY.into(), 0);
            #[cfg(not(target_vendor = "apple"))]
            let _ = libc::ioctl(0, libc::TIOCSCTTY, 0);
            Ok(())
        });
    }
    command.spawn()
}
