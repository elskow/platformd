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

/// Members in dependency order: a link's target comes before the app that links
/// to it. Ties keep the spec's order, so the result is deterministic.
///
/// This is what makes a shutdown sequential rather than simultaneous: stop the
/// order backwards and the application goes down before its database, not with it.
pub fn start_order<'a>(members: &[&'a App]) -> Vec<&'a App> {
    let index: BTreeMap<&str, usize> = members
        .iter()
        .enumerate()
        .map(|(at, member)| (member.name.as_str(), at))
        .collect();
    let mut indegree = vec![0usize; members.len()];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
    for (at, app) in members.iter().enumerate() {
        for link in &app.links {
            if let Some(&provider) = index.get(link.as_str()) {
                dependents[provider].push(at);
                indegree[at] += 1;
            }
        }
    }
    let mut ready: std::collections::VecDeque<usize> =
        (0..members.len()).filter(|&at| indegree[at] == 0).collect();
    let mut order = Vec::with_capacity(members.len());
    while let Some(at) = ready.pop_front() {
        order.push(members[at]);
        for &dependent in &dependents[at] {
            indegree[dependent] -= 1;
            if indegree[dependent] == 0 {
                ready.push_back(dependent);
            }
        }
    }
    // Validation rejects cycles, so this only guards a caller that skipped it:
    // never drop a member just because it could not be ordered.
    if order.len() != members.len() {
        let placed: std::collections::BTreeSet<&str> =
            order.iter().map(|app| app.name.as_str()).collect();
        for member in members {
            if !placed.contains(member.name.as_str()) {
                order.push(member);
            }
        }
    }
    order
}

/// Dependents first: the reverse of [`start_order`].
pub fn stop_order<'a>(members: &[&'a App]) -> Vec<&'a App> {
    let mut order = start_order(members);
    order.reverse();
    order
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
