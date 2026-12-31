use crate::context::Api;
use crate::transport::RequestInfo;
use serde::Serialize;
use std::borrow::Cow;

const MAX_ROWS: usize = 14;
const MAX_WORKLOADS_EMPTY_QUERY: usize = 8;

#[derive(Serialize)]
struct Palette<'a> {
    rows: Vec<RowOut<'a>>,
}

#[derive(Serialize)]
struct RowOut<'a> {
    label: &'a str,
    hint: &'a str,
    url: &'a str,
}

struct Row<'a> {
    label: Cow<'a, str>,
    hint: &'static str,
    url: Cow<'a, str>,
}

pub fn search(api: &Api, role: crate::auth::Role, request: &impl RequestInfo) -> String {
    let query = request
        .query_value_cow("q")
        .map_or_default(|value| value.to_lowercase());
    let Ok(state) = api.store.load_shared(api.state_path_ref()) else {
        return r#"{"rows":[]}"#.to_string();
    };
    let mut found = Vec::new();
    let project_names = if query.is_empty() {
        Vec::new()
    } else {
        api.fleet().map_or_default(|fleet| {
            fleet
                .projects
                .iter()
                .map(|project| project.name.to_string())
                .collect()
        })
    };
    if query.is_empty() {
        push_pages(&mut found, role, "");
        push_workloads(&mut found, &state, "", MAX_WORKLOADS_EMPTY_QUERY);
    } else {
        push_pages(&mut found, role, &query);
        push_deployments(&mut found, &state, &project_names, &query);
        push_workloads(&mut found, &state, &query, MAX_ROWS);
    }
    found.truncate(MAX_ROWS);
    let rows: Vec<RowOut<'_>> = found
        .iter()
        .map(|row| RowOut {
            label: &row.label,
            hint: row.hint,
            url: &row.url,
        })
        .collect();
    serde_json::to_string(&Palette { rows })
        .unwrap_or_else(|_| r#"{"rows":[]}"#.to_string())
}

fn contains_ci(value: &str, lowercase_query: &str) -> bool {
    if value.is_ascii() && lowercase_query.is_ascii() {
        let value = value.as_bytes();
        let query = lowercase_query.as_bytes();
        if query.len() > value.len() {
            return false;
        }
        return value.windows(query.len()).any(|window| {
            window
                .iter()
                .zip(query)
                .all(|(left, right)| left.to_ascii_lowercase() == *right)
        });
    }
    value.to_lowercase().contains(lowercase_query)
}

fn push_pages(rows: &mut Vec<Row<'_>>, role: crate::auth::Role, query: &str) {
    let administer = role.can_administer_users();
    let pages = [
        (
            "New deployment",
            crate::handler::urls::DEPLOYMENTS_NEW,
            role.can_operate(),
        ),
        ("Connect repository", "/projects/new", role.can_operate()),
        ("Apps", crate::handler::urls::APPS, true),
        ("Backups", crate::handler::urls::BACKUPS, true),
        ("Manifest", "/spec", role.can_operate()),
        ("GitHub App", "/admin/github", administer),
        ("Settings", "/admin/settings", administer),
        ("Users", crate::handler::urls::USERS, administer),
        ("Registries", crate::handler::urls::REGISTRIES, administer),
        ("Audit log", crate::handler::urls::AUDIT, administer),
    ];
    for (label, url, allowed) in pages {
        if allowed && (query.is_empty() || contains_ci(label, query)) {
            rows.push(Row {
                label: Cow::Borrowed(label),
                hint: "page",
                url: Cow::Borrowed(url),
            });
        }
    }
}

fn push_deployments<'a>(
    rows: &mut Vec<Row<'a>>,
    state: &'a crate::runtime::workloads::State,
    projects: &'a [String],
    query: &str,
) {
    let mut deployments: Vec<&str> = state
        .workloads
        .values()
        .filter_map(|workload| workload.deployment.as_deref())
        .chain(projects.iter().map(String::as_str))
        .collect();
    deployments.sort_unstable();
    deployments.dedup();
    for name in deployments {
        if contains_ci(name, query) {
            let hint = if projects.iter().any(|project| project == name) {
                "project"
            } else {
                "deployment"
            };
            rows.push(Row {
                label: Cow::Borrowed(name),
                hint,
                url: Cow::Owned(format!("/apps#deploy-{name}")),
            });
        }
    }
}

fn push_workloads<'a>(
    rows: &mut Vec<Row<'a>>,
    state: &'a crate::runtime::workloads::State,
    query: &str,
    limit: usize,
) {
    let mut added = 0;
    for name in state.workloads.keys() {
        if added >= limit {
            break;
        }
        if !query.is_empty() && !contains_ci(name, query) {
            continue;
        }
        rows.push(Row {
            label: Cow::Borrowed(name),
            hint: "app",
            url: Cow::Owned(crate::handler::urls::app_detail(name)),
        });
        added += 1;
    }
}
