use std::os::unix::net::UnixStream;

pub const APPS_UID_ENV: &str = "PLATFORM_APPS_UID";
pub const APPS_GID_ENV: &str = "PLATFORM_APPS_GID";

pub fn expected_uid() -> u32 {
    std::env::var(APPS_UID_ENV)
        .ok()
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(0)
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
    let mut length = std::mem::size_of::<PeerCredentials>() as u32;
    // SAFETY: PeerCredentials matches struct ucred (i32, u32, u32) with
    // #[repr(C)]; both out-pointers are valid for the call; fd is open;
    // credentials is read only after a zero return.
    let result = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            (&mut credentials as *mut PeerCredentials).cast(),
            &mut length,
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
    // SAFETY: both out-pointers are valid stack slots; fd is open; values
    // are read only after a zero return.
    let result = unsafe { getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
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
