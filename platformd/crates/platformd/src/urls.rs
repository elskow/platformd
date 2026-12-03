pub const LOGIN: &str = "/auth/login";
pub const SETUP: &str = "/auth/setup";
pub const REGISTER: &str = "/auth/register";
pub const LOGOUT: &str = "/auth/logout";
pub const APPS: &str = "/apps";
pub const APPS_VALIDATE: &str = "/apps/validate";
pub const DEPLOYMENTS_NEW: &str = "/deployments/new";
pub const DEPLOYMENTS_CREATE: &str = "/deployments/create";
pub const DEPLOYMENTS_VALIDATE: &str = "/deployments/validate";
pub const BACKUPS: &str = "/backups";
pub const AUDIT: &str = "/admin/audit";
pub const USERS: &str = "/admin/users";
pub const USERS_CREATE: &str = "/admin/users/create";
pub const REGISTRIES: &str = "/admin/registries";
pub const REGISTRIES_ADD: &str = "/admin/registries/add";
pub const REGISTRIES_REMOVE: &str = "/admin/registries/remove";
pub const PALETTE: &str = "/palette";
pub const APPS_GROUP: &str = "/apps/group";
pub const IMAGES_RESOLVE: &str = "/images/resolve";

pub fn with_flash(target: &str, notice: Option<&str>, error: Option<&str>) -> String {
    let (path, fragment) = match target.split_once('#') {
        Some((path, fragment)) => (path, format!("#{fragment}")),
        None => (target, String::new()),
    };
    let mut query = String::new();
    let mut push = |key: &str, value: &str| {
        query.push(if query.is_empty() { '?' } else { '&' });
        query.push_str(key);
        query.push('=');
        query.push_str(&encode(value));
    };
    if let Some(notice) = notice {
        push("notice", notice);
    }
    if let Some(error) = error {
        push("error", error);
    }
    format!("{path}{query}{fragment}")
}

pub fn login_with_next(path: &str) -> String {
    format!("{LOGIN}?next={}", encode(path))
}

pub fn app_edit(name: &str) -> String {
    format!("{APPS}/{name}/edit")
}

pub fn app_detail(name: &str) -> String {
    format!("{APPS}/{name}")
}

pub fn app_restore(name: &str) -> String {
    format!("{APPS}/{name}/restore")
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
                out.push(char::from(byte));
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

    #[test]
    fn flash_values_land_before_the_fragment() {
        assert_eq!(
            with_flash("/apps#deploy-e2e", Some("Grouped 1 app into e2e."), None),
            "/apps?notice=Grouped%201%20app%20into%20e2e.#deploy-e2e"
        );
        assert_eq!(
            with_flash("/apps/x", None, Some("that isn't valid")),
            "/apps/x?error=that%20isn%27t%20valid"
        );
        assert_eq!(with_flash("/apps", None, None), "/apps");
    }
}
