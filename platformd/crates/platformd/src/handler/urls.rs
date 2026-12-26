pub const LOGIN: &str = "/auth/login";
pub const APPS: &str = "/apps";
pub const DEPLOYMENTS_NEW: &str = "/deployments/new";
pub const BACKUPS: &str = "/backups";
pub const AUDIT: &str = "/admin/audit";
pub const USERS: &str = "/admin/users";
pub const REGISTRIES: &str = "/admin/registries";
pub const APPS_GROUP: &str = "/apps/group";

pub fn with_flash(target: &str, notice: Option<&str>, error: Option<&str>) -> String {
    let (path, fragment) = match target.split_once('#') {
        Some((path, fragment)) => (path, format!("#{fragment}")),
        None => (target, String::new()),
    };
    let mut query = String::new();
    let has_query = path.contains('?');
    let mut push = |key: &str, value: &str| {
        let sep = if query.is_empty() && !has_query {
            '?'
        } else {
            '&'
        };
        query.push(sep);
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

pub fn app_detail(name: &str) -> String {
    format!("{APPS}/{name}")
}

pub fn app_env(name: &str) -> String {
    format!("{APPS}/{name}/env")
}

pub fn workload_retry(name: &str) -> String {
    format!("/workloads/{name}/retry")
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

    #[test]
    fn flash_values_preserve_existing_query_parameters() {
        assert_eq!(
            with_flash("/apps?tab=routes#deploy-e2e", Some("Saved."), None),
            "/apps?tab=routes&notice=Saved.#deploy-e2e"
        );
    }
}
