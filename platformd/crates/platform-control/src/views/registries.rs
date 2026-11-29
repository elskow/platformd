use askama::Template;

#[derive(Template)]
#[template(path = "registries.html")]
pub struct RegistriesPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub hosts: Vec<String>,
    pub notice: Option<String>,
    pub error: Option<String>,
}

pub fn build(
    nav: crate::views::Nav,
    hosts: Vec<String>,
    notice: Option<String>,
    error: Option<String>,
) -> RegistriesPage {
    RegistriesPage {
        viewer: nav.viewer,
        viewer_initial: nav.viewer_initial,
        csrf: nav.csrf,
        active: nav.active,
        can_administer: nav.can_administer,
        can_audit: nav.can_audit,
        can_operate: nav.can_operate,
        hosts,
        notice,
        error,
    }
}
