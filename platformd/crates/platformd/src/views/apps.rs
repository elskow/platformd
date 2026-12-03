use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRow {
    pub name: String,
    pub kind: &'static str,
    pub lifecycle: &'static str,
    pub detail: String,
    pub remedy: String,
    pub port: u16,
    pub url: Option<String>,
    pub has_backup: bool,
    pub has_lastgood: bool,
    pub image: String,
    pub deployment: Option<String>,
}

impl AppRow {
    pub fn has_route(&self) -> bool {
        self.url.is_some()
    }

    pub fn route(&self) -> &str {
        self.url.as_deref().unwrap_or_default()
    }

    pub fn route_label(&self) -> &str {
        let url = self.route();
        url.strip_prefix("https://").unwrap_or(url)
    }

    pub fn wants_retry(&self) -> bool {
        matches!(self.lifecycle, "failed" | "unconfigured")
    }
}

pub fn app_row(
    app: &platform_domain::App,
    workload: Option<&crate::runtime::workloads::WorkloadState>,
    lastgood: &Path,
    suffix: &str,
) -> AppRow {
    let (lifecycle, detail, remedy) = match workload {
        Some(workload) => {
            let guidance = crate::guidance::for_workload(workload);
            (
                workload.lifecycle.as_str(),
                guidance.detail_text(),
                guidance.remedy_text(),
            )
        }
        None => (
            "unconfigured",
            "Waiting for the node to apply this change.".to_string(),
            String::new(),
        ),
    };
    AppRow {
        name: app.name.to_string(),
        kind: app.kind.label(),
        lifecycle,
        detail,
        remedy,
        port: app.port.get(),
        url: app
            .kind
            .serves_traffic()
            .then(|| format!("https://{}.{suffix}", app.name)),
        has_backup: app.backup.is_some(),
        has_lastgood: lastgood.join(app.name.as_str()).is_dir(),
        image: app.image.as_str().to_string(),
        deployment: app.deployment_name().map(ToString::to_string),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "@sha256:1111111111111111111111111111111111111111111111111111111111111111";

    fn app(kind: platform_domain::Kind, name: &str) -> platform_domain::App {
        let raw = format!(
            "apps:\n  - name: {name}\n    kind: {}\n    profile: generic\n    image: registry/{name}:1{DIGEST}\n    port: 8101\n",
            match kind {
                platform_domain::Kind::Web => "web",
                platform_domain::Kind::Service => "service",
                platform_domain::Kind::Job => "job",
            }
        );
        platform_domain::parse(&raw).expect("valid yaml").remove(0)
    }

    #[test]
    fn only_traffic_serving_kinds_get_a_url() {
        let suffix = "helmyl.com";
        let web = app_row(
            &app(platform_domain::Kind::Web, "web"),
            None,
            Path::new("/nonexistent"),
            suffix,
        );
        assert_eq!(web.url.as_deref(), Some("https://web.helmyl.com"));
        let service = app_row(
            &app(platform_domain::Kind::Service, "api-db"),
            None,
            Path::new("/nonexistent"),
            suffix,
        );
        assert_eq!(service.url, None, "a service has no route");
        assert_eq!(service.lifecycle, "unconfigured");
        assert_eq!(service.remedy, "", "a service has no remedy to offer");
    }
}
