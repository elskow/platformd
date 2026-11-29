use crate::context::Api;
use crate::handler::{nav_for, viewer};
use crate::transport::{Request, Response};
use crate::views::palette::{PaletteRow, PaletteRows};

const MAX_ROWS: usize = 12;
const MAX_WORKLOADS_EMPTY_QUERY: usize = 8;

pub fn rows(api: &Api, request: &Request) -> Response {
    let current = crate::session!(viewer(api, request));
    let nav = nav_for(&current, "dashboard");
    let query = request.query_value("q").unwrap_or_default().to_lowercase();
    let state = match api.store.load(&api.state_path()) {
        Ok(state) => state,
        Err(error) => return Response::server_error(error),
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
    crate::handler::apps::respond_html(PaletteRows { rows: found })
}

fn push_pages(rows: &mut Vec<PaletteRow>, nav: &crate::views::Nav, query: &str) {
    let pages = [
        (
            "New deployment",
            crate::urls::DEPLOYMENTS_NEW,
            nav.can_operate,
        ),
        ("Add component", crate::urls::APPS_NEW, nav.can_operate),
        ("Components", crate::urls::APPS, true),
        ("Backups", crate::urls::BACKUPS, true),
        ("Users", crate::urls::USERS, nav.can_administer),
        ("Registries", crate::urls::REGISTRIES, nav.can_administer),
        ("Audit log", crate::urls::AUDIT, nav.can_audit),
    ];
    for (label, url, allowed) in pages {
        if allowed && (query.is_empty() || label.to_lowercase().contains(query)) {
            rows.push(PaletteRow {
                label: label.to_string(),
                hint: "page",
                url: url.to_string(),
            });
        }
    }
}

fn push_deployments(
    rows: &mut Vec<PaletteRow>,
    state: &platform_runtime::workloads::State,
    query: &str,
) {
    let mut deployments: Vec<&str> = state
        .workloads
        .values()
        .filter_map(|workload| workload.deployment.as_deref())
        .collect();
    deployments.sort();
    deployments.dedup();
    for name in deployments {
        if name.to_lowercase().contains(query) {
            rows.push(PaletteRow {
                label: name.to_string(),
                hint: "deployment",
                url: format!("/#deploy-{name}"),
            });
        }
    }
}

fn push_workloads(
    rows: &mut Vec<PaletteRow>,
    state: &platform_runtime::workloads::State,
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
        rows.push(PaletteRow {
            label: name.clone(),
            hint: "component",
            url: format!("/apps/{name}/edit"),
        });
        added += 1;
    }
}
