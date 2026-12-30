use crate::context::Api;
use crate::transport::Request;

const MAX_ROWS: usize = 14;
const MAX_WORKLOADS_EMPTY_QUERY: usize = 8;

pub fn search(api: &Api, current: &crate::context::Session, request: &Request) -> String {
    let account = &current.account;
    let query = request.query_value("q").unwrap_or_default().to_lowercase();
    let Ok(state) = api.store.load_shared(api.state_path_ref()) else {
        return serde_json::json!({ "rows": [] }).to_string();
    };
    let mut found = Vec::new();
    let project_names: Vec<String> = api.fleet().map_or_default(|fleet| {
        fleet
            .projects
            .iter()
            .map(|project| project.name.to_string())
            .collect()
    });
    if query.is_empty() {
        push_pages(&mut found, account, "");
        push_workloads(&mut found, &state, "", MAX_WORKLOADS_EMPTY_QUERY);
    } else {
        push_pages(&mut found, account, &query);
        push_deployments(&mut found, &state, &project_names, &query);
        push_workloads(&mut found, &state, &query, MAX_ROWS);
    }
    found.truncate(MAX_ROWS);
    let rows: Vec<_> = found
        .iter()
        .map(|row| serde_json::json!({ "label": row.label, "hint": row.hint, "url": row.url }))
        .collect();
    serde_json::json!({ "rows": rows }).to_string()
}

fn push_pages(rows: &mut Vec<Row>, account: &crate::auth::Account, query: &str) {
    let administer = account.can_administer_users();
    let pages = [
        (
            "New deployment",
            crate::handler::urls::DEPLOYMENTS_NEW,
            account.can_operate(),
        ),
        ("Connect repository", "/projects/new", account.can_operate()),
        ("Apps", crate::handler::urls::APPS, true),
        ("Backups", crate::handler::urls::BACKUPS, true),
        ("apps.yaml", "/spec", account.can_operate()),
        ("GitHub App", "/admin/github", administer),
        ("Settings", "/admin/settings", administer),
        ("Users", crate::handler::urls::USERS, administer),
        ("Registries", crate::handler::urls::REGISTRIES, administer),
        ("Audit log", crate::handler::urls::AUDIT, administer),
    ];
    for (label, url, allowed) in pages {
        if allowed && (query.is_empty() || label.to_lowercase().contains(query)) {
            rows.push(Row {
                label: label.to_string(),
                hint: "page",
                url: url.to_string(),
            });
        }
    }
}

fn push_deployments(
    rows: &mut Vec<Row>,
    state: &crate::runtime::workloads::State,
    projects: &[String],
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
        if name.to_lowercase().contains(query) {
            let hint = if projects.iter().any(|project| project == name) {
                "project"
            } else {
                "deployment"
            };
            rows.push(Row {
                label: name.to_string(),
                hint,
                url: format!("/apps#deploy-{name}"),
            });
        }
    }
}

fn push_workloads(
    rows: &mut Vec<Row>,
    state: &crate::runtime::workloads::State,
    query: &str,
    limit: usize,
) {
    let mut added = 0;
    for name in state.workloads.keys() {
        if added >= limit {
            break;
        }
        if !query.is_empty() && !name.to_lowercase().contains(query) {
            continue;
        }
        rows.push(Row {
            label: name.clone(),
            hint: "app",
            url: crate::handler::urls::app_detail(name),
        });
        added += 1;
    }
}

struct Row {
    label: String,
    hint: &'static str,
    url: String,
}
