use std::os::unix::net::UnixStream;

pub const APPS_UID_ENV: &str = "PLATFORM_APPS_UID";
pub const APPS_GID_ENV: &str = "PLATFORM_APPS_GID";

/// The uid allowed to call the helper, from the environment.
///
/// Absence is an error, not a default: silently falling back to 0 makes a missing
/// or misspelled variable look like a permission bug ("not the platform uid 0").
pub fn expected_uid() -> Result<u32, String> {
    let raw = std::env::var(APPS_UID_ENV)
        .map_err(|_| format!("{APPS_UID_ENV} is not set; the helper cannot authorise callers"))?;
    raw.parse()
        .map_err(|_| format!("{APPS_UID_ENV}={raw:?} is not a uid"))
}

pub fn authorize(stream: &UnixStream, expected: u32) -> Result<(), String> {
    match caller_uid(stream) {
        Ok(uid) if uid == expected => Ok(()),
        Ok(uid) => Err(format!(
            "caller uid {uid} is not the platform uid {expected}"
        )),
        Err(e) => Err(e),
    }
}

#[cfg(target_os = "linux")]
pub fn caller_uid(stream: &UnixStream) -> Result<u32, String> {
    use std::os::fd::AsRawFd;

    #[repr(C)]
    #[derive(Default)]
    struct PeerCredentials {
        pid: i32,
        uid: u32,
        gid: u32,
    }

    const SOL_SOCKET: i32 = 1;
    const SO_PEERCRED: i32 = 17;

    extern "C" {
        fn getsockopt(
            socket: i32,
            level: i32,
            name: i32,
            value: *mut core::ffi::c_void,
            length: *mut u32,
        ) -> i32;
    }

    let mut credentials = PeerCredentials::default();
    // `socklen_t` is u32 on Linux; the struct is 12 bytes, so this cannot truncate.
    let mut length = u32::try_from(std::mem::size_of::<PeerCredentials>()).unwrap_or(u32::MAX);
    // SAFETY: `getsockopt(SO_PEERCRED)` writes one `struct ucred` (three i32/u32
    // fields, matching `PeerCredentials`) through the pointer. `length` starts at
    // that struct's own size, so the kernel cannot write past it, and
    // `credentials` outlives the call.
    let result = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            std::ptr::from_mut(&mut credentials).cast(),
            &raw mut length,
        )
    };
    if result != 0 {
        return Err(format!(
            "cannot read peer credentials: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(credentials.uid)
}

#[cfg(target_os = "macos")]
pub fn caller_uid(stream: &UnixStream) -> Result<u32, String> {
    use std::os::fd::AsRawFd;

    extern "C" {
        fn getpeereid(socket: i32, uid: *mut u32, gid: *mut u32) -> i32;
    }

    let mut uid: u32 = 0;
    let mut gid: u32 = 0;
    // SAFETY: `getpeereid` writes exactly one `uid_t` and one `gid_t` (both u32)
    // through the two out-pointers, which point at live locals.
    let result = unsafe { getpeereid(stream.as_raw_fd(), &raw mut uid, &raw mut gid) };
    if result != 0 {
        return Err(format!(
            "cannot read peer credentials: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(uid)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn caller_uid(_stream: &UnixStream) -> Result<u32, String> {
    Err("peer credential checks are not implemented for this platform".into())
}
