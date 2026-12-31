use crate::context::Api;
use crate::transport::{Request, Response};
use platform_domain::Name;
use std::sync::Arc;

#[derive(serde::Deserialize)]
struct GroupBody {
    deployment: String,
    apps: Vec<String>,
}

pub(super) fn group_api(api: &Api, request: &Request, actor: &str) -> Response {
    let body: GroupBody = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if let Ok(fleet) = api.fleet() {
        for value in &body.apps {
            if let Ok(name) = Name::new(value.as_str()) {
                if let Some(project) = fleet
                    .origins
                    .get(&name)
                    .and_then(crate::runtime::projects::Origin::project_name)
                {
                    let error = super::apps::project_owned_error(value, project);
                    return Response::error(409, &error.to_string());
                }
            }
        }
    }
    match super::apps::move_apps(api, actor, &body.deployment, &body.apps) {
        Ok((deployment, moved)) => Response::json(
            200,
            serde_json::json!({ "deployment": deployment, "moved": moved }).to_string(),
        ),
        Err(error) => Response::error(400, &error),
    }
}

#[derive(serde::Deserialize)]
struct RoleBody {
    role: String,
}

pub(super) fn detail_api(
    raw_name: &str,
    api: &Api,
    can_operate: super::apps::CanOperate,
    lines: Option<usize>,
) -> Response {
    if let Err(e) = Name::new(raw_name) {
        return Response::error(400, &e.to_string());
    }
    let loaded = match lines {
        Some(count) => super::apps::DetailView::load_with_lines(api, raw_name, can_operate, count),
        None => super::apps::DetailView::load(api, raw_name, can_operate),
    };
    match loaded {
        Some(view) => Response::json(200, view.to_json()),
        None => Response::error(404, &format!("unknown app {raw_name}")),
    }
}

#[derive(serde::Serialize)]
struct DashboardResponse<'a> {
    summary: crate::views::Summary,
    attention: Vec<crate::views::WorkloadRow>,
    attention_total: usize,
    project_issues: Vec<ProjectIssue<'a>>,
    unmanaged: &'a [String],
}

#[derive(serde::Serialize)]
struct ProjectIssue<'a> {
    name: &'a str,
    repo: &'a str,
    branch: &'a str,
    state: &'static str,
    last_error: Option<String>,
}

pub(super) fn dashboard_api(api: &Api) -> Response {
    let state = match api.store.load_shared(api.state_path_ref()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let (memory, load, uptime) = api.host_metrics();
    let nginx = api.cached_nginx();
    let derived = api.history_summary_cached();
    let fleet = api.fleet().ok();
    let unmanaged = fleet.as_ref().map(|fleet| api.unmanaged_units(&fleet.apps));
    let key = crate::context::DashboardKey {
        state: Arc::clone(&state),
        history: Arc::clone(&derived),
        fleet: fleet.as_ref().map(Arc::clone),
        unmanaged: unmanaged.as_ref().map(Arc::clone),
        memory,
        load,
        uptime,
        nginx,
        projects_revision: api.projects.state_revision(),
    };
    if let Some(body) = api.cached_dashboard(&key) {
        return Response::json_shared(200, body);
    }
    let mine = crate::views::Dashboard::build(&state);
    let summary = crate::views::summarise_with(&state, &derived, nginx, memory, load, uptime);
    let project_issues: Vec<_> = fleet.as_ref().map_or_default(|fleet| {
        fleet
            .projects
            .iter()
            .filter_map(|source| {
                let status = api.projects.view_snapshot(&source.name).status;
                let stale_reason = fleet
                    .stale
                    .iter()
                    .find(|stale| stale.project == source.name)
                    .map(|stale| stale.reason.clone());
                let is_stale = stale_reason.is_some();
                if status.last_error.is_none() && !is_stale {
                    return None;
                }
                Some(ProjectIssue {
                    name: source.name.as_str(),
                    repo: source.repo.as_str(),
                    branch: &source.branch,
                    state: if status.last_error.is_some() {
                        "error"
                    } else {
                        "stale"
                    },
                    last_error: status.last_error.or(stale_reason),
                })
            })
            .collect()
    });
    let response = DashboardResponse {
        summary,
        attention: mine.attention,
        attention_total: mine.attention_total,
        project_issues,
        unmanaged: unmanaged.as_deref().unwrap_or(&[]),
    };
    match serde_json::to_string(&response) {
        Ok(body) => {
            let body: Arc<str> = Arc::from(body);
            api.store_dashboard(key, Arc::clone(&body));
            Response::json_shared(200, body)
        }
        Err(error) => Response::server_error(error),
    }
}

#[derive(serde::Serialize)]
struct UserRow<'a> {
    username: &'a str,
    role: &'static str,
    created_at: u64,
    disabled: bool,
}

#[derive(serde::Serialize)]
struct UsersView<'a> {
    users: Vec<UserRow<'a>>,
    roles: Vec<&'static str>,
}

pub(super) fn users_api(api: &Api) -> Response {
    let Ok(guard) = api.auth.read() else {
        return Response::server_error("auth state poisoned");
    };
    let view = UsersView {
        users: guard
            .accounts
            .iter()
            .map(|account| UserRow {
                username: &account.username,
                role: account.role.as_str(),
                created_at: account.created_at,
                disabled: account.disabled,
            })
            .collect(),
        roles: crate::auth::Role::ALL
            .iter()
            .map(|role| role.as_str())
            .collect(),
    };
    match serde_json::to_string(&view) {
        Ok(body) => Response::json(200, body),
        Err(error) => Response::server_error(error),
    }
}

pub(super) fn registries_api(api: &Api) -> Response {
    let path = api.registry_auth_path();
    let hosts: Vec<String> = match crate::runtime::registry_auth::load(&path) {
        Ok(file) => file.hosts().iter().map(ToString::to_string).collect(),
        Err(crate::runtime::registry_auth::AuthError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            Vec::new()
        }
        Err(e) => return Response::server_error(e),
    };
    Response::json(200, serde_json::json!({ "hosts": hosts }).to_string())
}

pub(super) fn traces_api(api: &Api) -> Response {
    Response::json(200, api.traces_json())
}

#[derive(serde::Serialize)]
struct AuditEntryView<'a> {
    at: u64,
    actor: &'a str,
    action: &'a str,
    failed: bool,
    subject: Option<&'a str>,
    detail: Option<&'a str>,
}

#[derive(serde::Serialize)]
struct AuditView<'a> {
    entries: Vec<AuditEntryView<'a>>,
}

pub(super) fn audit_api(api: &Api) -> Response {
    let Ok(guard) = api.auth.read() else {
        return Response::server_error("auth state poisoned");
    };
    let view = AuditView {
        entries: guard
            .audit
            .recent(200)
            .iter()
            .map(|entry| AuditEntryView {
                at: entry.at,
                actor: &entry.actor,
                action: &entry.action,
                failed: entry.action.starts_with("failed"),
                subject: entry.subject.as_deref(),
                detail: entry.detail.as_deref(),
            })
            .collect(),
    };
    match serde_json::to_string(&view) {
        Ok(body) => Response::json(200, body),
        Err(error) => Response::server_error(error),
    }
}

pub(super) fn user_action_api(
    api: &Api,
    current: &crate::context::Session,
    name: &str,
    action: &str,
    request: &Request,
) -> Response {
    use crate::auth::Role;
    match action {
        "role" => {
            let body: RoleBody = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            let role = match body.role.parse::<Role>() {
                Ok(role) => role,
                Err(e) => return Response::error(400, &e.to_string()),
            };
            match super::users::set_user_role(api, current, name, role) {
                Ok(()) => Response::json(
                    200,
                    serde_json::json!({ "username": name, "role": role.as_str() }).to_string(),
                ),
                Err(error) => Response::error(400, &error),
            }
        }
        "toggle" => match super::users::toggle_user(api, current, name) {
            Ok(disabled) => Response::json(
                200,
                serde_json::json!({ "username": name, "disabled": disabled }).to_string(),
            ),
            Err(error) => Response::error(400, &error),
        },
        "password" => {
            #[derive(serde::Deserialize)]
            struct Body {
                password: String,
            }
            let body: Body = match request.json() {
                Ok(body) => body,
                Err(response) => return response,
            };
            match super::users::set_user_password(api, current, name, &body.password) {
                Ok(()) => Response::json(200, serde_json::json!({ "username": name }).to_string()),
                Err(error) => Response::error(400, &error),
            }
        }
        _ => Response::error(404, "not found"),
    }
}

#[derive(serde::Serialize)]
struct SessionResponse<'a> {
    user: &'a str,
    role: &'a str,
    csrf: &'a str,
    can_operate: bool,
    can_administer: bool,
}

pub(super) fn session_api(account: &crate::auth::Account, csrf: &str) -> Response {
    let body = serde_json::to_string(&SessionResponse {
        user: &account.username,
        role: account.role.as_str(),
        csrf,
        can_operate: account.can_operate(),
        can_administer: account.can_administer_users(),
    })
    .unwrap_or_else(|_| "{}".to_string());
    Response::json(200, body)
}

pub(super) fn reconcile_api(api: &Api) -> Response {
    match crate::reconcile::Reconcile::for_api(api).tick_now() {
        Ok(summary) => Response::json(200, summary.to_json()),
        Err(e) => Response::server_error(e),
    }
}

pub(super) fn list_apps(api: &Api) -> Response {
    match api.store.snapshot_shared(api.state_path_ref()) {
        Ok(body) => Response::json_shared(200, body),
        Err(e) => Response::server_error(e),
    }
}

pub(super) fn console_apps(api: &Api) -> Response {
    let state = match api.store.load_shared(api.state_path_ref()) {
        Ok(state) => state,
        Err(e) => return Response::server_error(e),
    };
    let fleet = match api.fleet() {
        Ok(fleet) => fleet,
        Err(message) => return Response::error(500, &message),
    };
    let config = api.config();
    let mut view = crate::views::api::view_apps(
        &fleet,
        &api.projects,
        &state,
        &config.dns.suffix,
        config.policy.fleet,
        config.policy.projects,
        config.policy.sleep,
    );
    let attach = |row: &mut crate::views::apps::AppRow| {
        if matches!(
            row.lifecycle,
            crate::runtime::workloads::Lifecycle::Running
                | crate::runtime::workloads::Lifecycle::Frozen
        ) {
            row.memory_mib = crate::runtime::metrics::workload_memory_mib(&row.name);
        }
    };
    for card in &mut view.deployments {
        for member in &mut card.members {
            attach(member);
        }
    }
    for row in &mut view.ungrouped {
        attach(row);
    }
    Response::json(200, view.to_json())
}

pub(super) fn retry_api(raw_name: &str, api: &Api) -> Response {
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => return Response::error(400, &e.to_string()),
    };
    match crate::reconcile::Reconcile::for_api(api).retry(&name) {
        Ok(retried) => {
            let body = serde_json::json!({ "retried": retried, "name": name.as_str() });
            Response::json(200, body.to_string())
        }
        Err(e) => Response::server_error(e),
    }
}
