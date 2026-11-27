use askama::Template;

#[derive(Template)]
#[template(path = "users.html")]
pub struct UsersPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub users: Vec<UserRow>,
    pub notice: Option<String>,
    pub error: Option<String>,
}

pub struct RoleChoice {
    pub name: &'static str,
    pub selected: bool,
}

pub struct UserRow {
    pub username: String,
    pub role: &'static str,
    pub role_choices: Vec<RoleChoice>,
    pub created: String,
    pub disabled: bool,
    pub is_self: bool,
}

pub fn build(
    nav: crate::api::dashboard::Nav,
    accounts: &crate::auth::Accounts,
    viewer: &str,
    notice: Option<String>,
    error: Option<String>,
) -> UsersPage {
    let mut users: Vec<UserRow> = accounts
        .iter()
        .map(|account| UserRow {
            username: account.username.clone(),
            role: account.role.as_str(),
            role_choices: crate::auth::Role::ALL
                .iter()
                .map(|role| RoleChoice {
                    name: role.as_str(),
                    selected: *role == account.role,
                })
                .collect(),
            created: format_age(account.created_at),
            disabled: account.disabled,
            is_self: account.username.as_str() == viewer,
        })
        .collect();
    users.sort_by(|left, right| left.username.cmp(&right.username));

    UsersPage {
        viewer: nav.viewer,
        viewer_initial: nav.viewer_initial,
        csrf: nav.csrf,
        active: nav.active,
        can_administer: nav.can_administer,
        can_audit: nav.can_audit,
        can_operate: nav.can_operate,
        users,
        notice,
        error,
    }
}

fn format_age(since: u64) -> String {
    let now = crate::unix_now();
    let age = now.saturating_sub(since);
    match age {
        0..=59 => format!("{age}s ago"),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}
