use crate::context::Api;
use crate::transport::Request;

const MAX_ROWS: usize = 12;
const MAX_WORKLOADS_EMPTY_QUERY: usize = 8;

pub fn search(api: &Api, current: &crate::context::Session, request: &Request) -> String {
    let nav = crate::views::Nav::for_account(&current.account, current.csrf.clone(), "dashboard");
    let query = request.query_value("q").unwrap_or_default().to_lowercase();
    let Ok(state) = api.store.load(&api.state_path()) else {
        return serde_json::json!({ "rows": [] }).to_string();
    };
    let mut found = Vec::new();
    if query.is_empty() {
        push_pages(&mut found, &nav, "");
        push_workloads(&mut found, &state, "", MAX_WORKLOADS_EMPTY_QUERY);
    } else {
        push_pages(&mut found, &nav, &query);
        push_deployments(&mut found, &state, &query);
        push_workloads(&mut found, &state, &query, MAX_ROWS);
    }
    found.truncate(MAX_ROWS);
    let rows: Vec<_> = found
        .iter()
        .map(|row| serde_json::json!({ "label": row.label, "hint": row.hint, "url": row.url }))
        .collect();
    serde_json::json!({ "rows": rows }).to_string()
}

fn push_pages(rows: &mut Vec<Row>, nav: &crate::views::Nav, query: &str) {
    let pages = [
        (
            "New deployment",
            crate::urls::DEPLOYMENTS_NEW,
            nav.can_operate,
        ),
        ("Apps", crate::urls::APPS, true),
        ("Backups", crate::urls::BACKUPS, true),
        ("Users", crate::urls::USERS, nav.can_administer),
        ("Registries", crate::urls::REGISTRIES, nav.can_administer),
        ("Audit log", crate::urls::AUDIT, nav.can_audit),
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

fn push_deployments(rows: &mut Vec<Row>, state: &crate::runtime::workloads::State, query: &str) {
    let mut deployments: Vec<&str> = state
        .workloads
        .values()
        .filter_map(|workload| workload.deployment.as_deref())
        .collect();
    deployments.sort_unstable();
    deployments.dedup();
    for name in deployments {
        if name.to_lowercase().contains(query) {
            rows.push(Row {
                label: name.to_string(),
                hint: "deployment",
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
            url: crate::urls::app_detail(name),
        });
        added += 1;
    }
}

struct Row {
    label: String,
    hint: &'static str,
    url: String,
}
