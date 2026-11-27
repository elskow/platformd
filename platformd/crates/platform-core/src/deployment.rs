use crate::app::App;
use crate::name::Name;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct DeploymentGroup<'a> {
    pub name: Name,
    pub members: Vec<&'a App>,
}

impl<'a> DeploymentGroup<'a> {
    pub fn target_unit(&self) -> String {
        format!("deployment-{}.target", self.name)
    }

    pub fn member_names(&self) -> Vec<&'a Name> {
        self.members.iter().map(|app| &app.name).collect()
    }

    pub fn public_members(&self) -> Vec<&&'a App> {
        self.members
            .iter()
            .filter(|app| app.exposes_route())
            .collect()
    }
}

pub fn groups(apps: &[App]) -> BTreeMap<String, Vec<&App>> {
    let mut out: BTreeMap<String, Vec<&App>> = BTreeMap::new();
    for app in apps {
        if let Some(name) = app.deployment_name() {
            out.entry(name.to_string()).or_default().push(app);
        }
    }
    out
}

pub fn named<'a>(apps: &'a [App], name: &str) -> Option<DeploymentGroup<'a>> {
    let members = apps
        .iter()
        .filter(|app| app.deployment_name() == Some(name))
        .collect::<Vec<_>>();
    if members.is_empty() {
        return None;
    }
    Name::new(name.to_string())
        .ok()
        .map(|name| DeploymentGroup { name, members })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, deployment: Option<&str>) -> App {
        let yaml = format!(
            "name: {name}\nprofile: generic\nimage: r/a@sha256:{}\nport: {}\nhealth: tcp\n{}",
            "a".repeat(64),
            if name.len().is_multiple_of(2) {
                9001
            } else {
                9002
            },
            deployment
                .map(|group| format!("deployment: {group}\n"))
                .unwrap_or_default()
        );
        let mut app: App = serde_yaml::from_str(&yaml).expect("app");
        if deployment.is_some() {
            app.kind = crate::Kind::Service;
        }
        app
    }

    #[test]
    fn workloads_sharing_a_deployment_are_grouped() {
        let apps = vec![
            app("shop-db", Some("shop")),
            app("shop-cache", Some("shop")),
            app("lonely-app", None),
        ];
        let grouped = groups(&apps);
        assert_eq!(
            grouped.len(),
            1,
            "an ungrouped workload forms no deployment"
        );
        assert_eq!(grouped["shop"].len(), 2);
    }

    #[test]
    fn a_named_group_exposes_its_members() {
        let apps = vec![
            app("shop-db", Some("shop")),
            app("shop-cache", Some("shop")),
        ];
        let group = named(&apps, "shop").expect("group exists");
        assert_eq!(group.name.as_str(), "shop");
        assert_eq!(group.members.len(), 2);
    }

    #[test]
    fn an_unknown_deployment_name_yields_nothing() {
        let apps = vec![app("shop-db", Some("shop"))];
        assert!(named(&apps, "nope").is_none());
    }

    #[test]
    fn the_target_unit_name_is_derived_from_the_deployment() {
        let apps = vec![app("shop-db", Some("shop"))];
        let group = named(&apps, "shop").expect("group");
        assert_eq!(group.target_unit(), "deployment-shop.target");
    }

    #[test]
    fn public_members_are_the_ones_that_get_a_route() {
        let apps = vec![app("shop-db", Some("shop"))];
        let group = named(&apps, "shop").expect("group");
        assert!(
            group.public_members().is_empty(),
            "services get no route, so a service-only deployment has no public URL"
        );
    }
}
