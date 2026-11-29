pub const LOGIN: &str = "/auth/login";
pub const SETUP: &str = "/auth/setup";
pub const REGISTER: &str = "/auth/register";
pub const LOGOUT: &str = "/auth/logout";
pub const ACCOUNT: &str = "/account";
pub const ACCOUNT_PASSWORD: &str = "/account/password";
pub const APPS: &str = "/apps";
pub const APPS_NEW: &str = "/apps/new";
pub const APPS_CREATE: &str = "/apps/create";
pub const APPS_VALIDATE: &str = "/apps/validate";
pub const DEPLOYMENTS_NEW: &str = "/deployments/new";
pub const DEPLOYMENTS_CREATE: &str = "/deployments/create";
pub const DEPLOYMENTS_MEMBERS: &str = "/deployments/members";
pub const DEPLOYMENTS_VALIDATE: &str = "/deployments/validate";
pub const BACKUPS: &str = "/backups";
pub const AUDIT: &str = "/admin/audit";
pub const USERS: &str = "/admin/users";
pub const USERS_CREATE: &str = "/admin/users/create";
pub const REGISTRIES: &str = "/admin/registries";
pub const REGISTRIES_ADD: &str = "/admin/registries/add";
pub const REGISTRIES_REMOVE: &str = "/admin/registries/remove";
pub const RECONCILE: &str = "/reconcile";
pub const PALETTE: &str = "/palette";
pub const STATIC_HTMX: &str = "/static/htmx-2.0.11.min.js";
pub const STATIC_CONSOLE: &str = "/static/console-v2.js";
pub const IMAGES_RESOLVE: &str = "/images/resolve";

pub fn login_with_next(path: &str) -> String {
    format!("{LOGIN}?next={}", encode(path))
}

pub fn app_edit(name: &str) -> String {
    format!("{APPS}/{name}/edit")
}

pub fn app_update(name: &str) -> String {
    format!("{APPS}/{name}/update")
}

pub fn app_delete(name: &str) -> String {
    format!("{APPS}/{name}/delete")
}

pub fn app_env(name: &str) -> String {
    format!("{APPS}/{name}/env")
}

pub fn workload_retry(name: &str) -> String {
    format!("/workloads/{name}/retry")
}

pub fn workload_restore(name: &str) -> String {
    format!("/workloads/{name}/restore")
}

pub fn workload_backup(name: &str) -> String {
    format!("/workloads/{name}/backup")
}

pub fn user_role(name: &str) -> String {
    format!("{USERS}/{name}/role")
}

pub fn user_toggle(name: &str) -> String {
    format!("{USERS}/{name}/toggle")
}

pub fn user_delete(name: &str) -> String {
    format!("{USERS}/{name}/delete")
}

pub fn user_password(name: &str) -> String {
    format!("{USERS}/{name}/password")
}

fn encode(raw: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_with_next_keeps_the_path_readable() {
        assert_eq!(login_with_next("/apps/new"), "/auth/login?next=/apps/new");
    }

    #[test]
    fn login_with_next_escapes_the_path() {
        assert_eq!(login_with_next("/a b?c"), "/auth/login?next=/a%20b%3Fc");
    }

    #[test]
    fn app_paths_are_built_from_the_workload_name() {
        assert_eq!(app_env("go-hello"), "/apps/go-hello/env");
        assert_eq!(workload_retry("go-hello"), "/workloads/go-hello/retry");
    }
}
