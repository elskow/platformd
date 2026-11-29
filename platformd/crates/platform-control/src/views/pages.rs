use askama::Template;

#[derive(Template)]
#[template(path = "account.html")]
pub struct AccountPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub username: String,
    pub role: &'static str,
    pub notice: Option<String>,
    pub error: Option<String>,
}
#[derive(Template)]
#[template(path = "confirm.html")]
pub struct ConfirmPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: String,
    pub cancel_href: String,
}

impl ConfirmPage {
    pub fn build(
        nav: crate::views::Nav,
        title: String,
        message: String,
        confirm_label: String,
        action: String,
        cancel_href: String,
    ) -> Self {
        ConfirmPage {
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            title,
            message,
            confirm_label,
            action,
            cancel_href,
        }
    }
}

#[derive(Template)]
#[template(path = "not_found.html")]
pub struct NotFoundPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub path: String,
}

impl NotFoundPage {
    pub fn build(nav: crate::views::Nav, path: String) -> Self {
        NotFoundPage {
            csrf: nav.csrf.clone(),
            viewer: nav.viewer.clone(),
            viewer_initial: nav.viewer_initial.clone(),
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            active: nav.active,
            path,
        }
    }
}

#[derive(Template)]
#[template(path = "error.html")]
pub struct ErrorPage {
    pub code: u16,
    pub summary: String,
    pub detail: String,
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
}

#[derive(Template)]
#[template(path = "audit.html")]
pub struct AuditPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub entries: Vec<AuditRow>,
}

pub struct AuditRow {
    pub at: String,
    pub actor: String,
    pub action: String,
    pub subject: String,
    pub detail: String,
}

impl AuditPage {
    pub fn build(nav: crate::views::Nav, log: &crate::auth::AuditLog, limit: usize) -> Self {
        AuditPage {
            viewer: nav.viewer,
            viewer_initial: nav.viewer_initial,
            csrf: nav.csrf,
            active: nav.active,
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            entries: log
                .recent(limit)
                .iter()
                .map(|entry| AuditRow {
                    at: format_stamp(entry.at),
                    actor: entry.actor.clone(),
                    action: entry.action.clone(),
                    subject: entry.subject.clone().unwrap_or_default(),
                    detail: entry.detail.clone().unwrap_or_default(),
                })
                .collect(),
        }
    }
}

impl AccountPage {
    pub fn build(
        nav: crate::views::Nav,
        account: &crate::auth::Account,
        notice: Option<String>,
        error: Option<String>,
    ) -> Self {
        AccountPage {
            viewer: nav.viewer,
            viewer_initial: nav.viewer_initial,
            csrf: nav.csrf,
            active: nav.active,
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate: nav.can_operate,
            username: account.username.clone(),
            role: account.role.as_str(),
            notice,
            error,
        }
    }
}

fn format_stamp(at: u64) -> String {
    let age = crate::unix_now().saturating_sub(at);
    match age {
        0..=59 => format!("{age}s ago"),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}
