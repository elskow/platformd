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
    pub port: u16,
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
                guidance.detail_text(),
                guidance.remedy_text(),
            )
        }
        None => (
            Lifecycle::Unconfigured,
            "Waiting for the node to apply this change.".to_string(),
            String::new(),
        ),
    };
    let configured_route = if app.kind.serves_traffic() {
        routes.iter().find(|route| route.name == app.name)
    } else {
        None
    };
    let route_host = configured_route.and_then(|route| match &route.host {
        Some(host) => Some(host.to_string()),
        None => platform_domain::Host::with_suffix(&route.name, suffix)
            .ok()
            .map(|host| host.to_string()),
    });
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
        port: workload.map_or(app.port.get(), |workload| workload.port),
        mem_limit_mib: app.mem.mib_value(),
        memory_mib: None,
        oom_kills: None,
        url,
        routed: configured_route.is_some(),
        route_host,
        has_backup: app.backup.is_some(),
        has_lastgood,
        image: app.image.as_str().to_string(),
        deployment: app.deployment_name().map(ToString::to_string),
        origin: origin_label,
        project,
        pending: workload.is_none(),
    }
}
