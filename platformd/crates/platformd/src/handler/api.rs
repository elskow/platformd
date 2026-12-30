use crate::context::Api;
use crate::transport::{Request, Response};
use platform_domain::Name;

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
    unmanaged: Vec<String>,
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
    let mine = crate::views::Dashboard::build(&state);
    let mut metrics = crate::runtime::metrics::read();
    metrics.nginx = api.nginx_metrics();
    let render = |history: &crate::history::History| {
        crate::views::summarise(
            &state,
            history,
            metrics.nginx,
            metrics.memory,
            metrics.load,
            metrics.uptime,
        )
    };
    let summary = match api.history.read() {
        Ok(history) => render(&history),
        Err(_) => render(&crate::history::History::default()),
    };
    let fleet = api.fleet().ok();
    let unmanaged = fleet.as_ref().map_or_default(|fleet| {
        let names: Vec<Name> = fleet.apps.iter().map(|app| app.name.clone()).collect();
        crate::runtime::install::unmanaged_units(&api.install_dirs(), &names)
    });
    let project_issues: Vec<_> = fleet.as_ref().map_or_default(|fleet| {
        fleet
            .projects
            .iter()
            .filter_map(|source| {
                let status = api.projects.status(&source.name);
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
        unmanaged,
    };
    match serde_json::to_string(&response) {
        Ok(body) => Response::json(200, body),
        Err(error) => Response::server_error(error),
    }
}

pub(super) fn users_api(api: &Api) -> Response {
    let Ok(guard) = api.auth.read() else {
        return Response::server_error("auth state poisoned");
    };
    let users: Vec<_> = guard
        .accounts
        .iter()
        .map(|account| {
            serde_json::json!({
                "username": account.username,
                "role": account.role.as_str(),
                "created_at": account.created_at,
                "disabled": account.disabled,
            })
        })
        .collect();
    Response::json(
        200,
        serde_json::json!({
            "users": users,
            "roles": crate::auth::Role::ALL.iter().map(|r| r.as_str()).collect::<Vec<_>>(),
        })
        .to_string(),
    )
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
    Response::json(
        200,
        serde_json::to_string(&api.traces()).unwrap_or_else(|_| "[]".to_string()),
    )
}

pub(super) fn audit_api(api: &Api) -> Response {
    let entries: Vec<_> = match api.auth.read() {
        Ok(guard) => guard
            .audit
            .recent(200)
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "at": entry.at,
                    "actor": entry.actor,
                    "action": entry.action,
                    "failed": entry.action.starts_with("failed"),
                    "subject": entry.subject,
                    "detail": entry.detail,
                })
            })
            .collect(),
        Err(_) => return Response::server_error("auth state poisoned"),
    };
    Response::json(200, serde_json::json!({ "entries": entries }).to_string())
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

pub(super) fn session_api(current: &crate::context::Session) -> Response {
    let body = serde_json::json!({
        "user": current.account.username,
        "role": current.account.role.as_str(),
        "csrf": current.csrf,
        "can_operate": current.account.can_operate(),
        "can_administer": current.account.can_administer_users(),
    });
    Response::json(200, body.to_string())
}

pub(super) fn reconcile_api(api: &Api) -> Response {
    match crate::reconcile::Reconcile::for_api(api).tick_now() {
        Ok(summary) => Response::json(200, summary.to_json()),
        Err(e) => Response::server_error(e),
    }
}

pub(super) fn list_apps(api: &Api) -> Response {
    match api.store.load_shared(api.state_path_ref()) {
        Ok(state) => Response::json(200, state.snapshot().to_json()),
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
