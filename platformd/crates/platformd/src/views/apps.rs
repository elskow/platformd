use crate::runtime::workloads::Lifecycle;
use platform_domain::Kind;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "API view row mirrors independent boolean status flags"
)]
pub struct AppRow {
    pub name: String,
    pub kind: Kind,
    pub lifecycle: Lifecycle,
    pub detail: String,
    pub remedy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    pub mem_limit_mib: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oom_kills: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub routed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_host: Option<String>,
    pub has_backup: bool,
    pub always_on: bool,
    #[serde(skip)]
    pub has_lastgood: bool,
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    pub origin: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub pending: bool,
}

pub(crate) fn effective_route_host(
    app: &platform_domain::App,
    routes: &[platform_domain::RouteSource],
    suffix: &str,
) -> Option<String> {
    if !app.exposes_route() {
        return None;
    }
    let entry = routes.iter().find(|route| route.name == app.name);
    if entry.is_some_and(|route| route.disabled) {
        return None;
    }
    match entry.and_then(|route| route.host.as_ref()) {
        Some(host) => Some(host.to_string()),
        None => {
            if suffix.trim().is_empty() {
                None
            } else {
                platform_domain::Host::with_suffix(&app.name, suffix)
                    .ok()
                    .map(|host| host.to_string())
            }
        }
    }
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the row mirrors its bool field; the caller owns the filesystem predicate"
)]
pub fn app_row(
    app: &platform_domain::App,
    workload: Option<&crate::runtime::workloads::WorkloadState>,
    has_lastgood: bool,
    suffix: &str,
    origin: &crate::runtime::projects::Origin,
    routes: &[platform_domain::RouteSource],
) -> AppRow {
    let (lifecycle, detail, remedy) = match workload {
        Some(workload) => {
            let guidance = crate::views::guidance::for_workload(workload);
            (
                workload.lifecycle,
                guidance.detail_text().to_string(),
                guidance.remedy_text().to_string(),
            )
        }
        None => (
            Lifecycle::Unconfigured,
            "Waiting for the node to apply this change.".to_string(),
            String::new(),
        ),
    };
    let route_host = effective_route_host(app, routes, suffix);
    let is_routed = route_host.is_some();
    let url = route_host.as_ref().map(|host| format!("https://{host}"));
    let (origin_label, project) = match origin {
        crate::runtime::projects::Origin::Local => ("local", None),
        crate::runtime::projects::Origin::Project(name) => ("project", Some(name.clone())),
    };
    AppRow {
        name: app.name.to_string(),
        kind: app.kind,
        lifecycle,
        detail,
        remedy,
        port: app.container_port(),
        mem_limit_mib: app.mem.mib_value(),
        memory_mib: None,
        oom_kills: None,
        url,
        routed: is_routed,
        route_host,
        has_backup: app.backup.is_some(),
        always_on: app.always_on,
        has_lastgood,
        image: app.image.as_str().to_string(),
        deployment: app.deployment_name().map(ToString::to_string),
        origin: origin_label,
        project,
        pending: workload.is_none(),
    }
}
