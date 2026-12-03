use crate::auth::Role;
use crate::context::{Api, Session};
use crate::transport::{Request, Response};

pub(super) fn items(request: &Request, api: &Api) -> Option<Response> {
    if let Some(name) = env_target(&request.path) {
        return Some(env_route(request, api, name));
    }
    if request.method == "POST" {
        if let Some(name) = backup_target(&request.path) {
            return Some(backup_now(request, api, name));
        }
    }
    if let Some(name) = form_target(&request.path) {
        if request.method == "GET" && request.path.ends_with("/form") {
            return Some(edit_form(request, api, name));
        }
    }
    if let Some(name) = app_target(&request.path) {
        if request.method == "PUT" || request.method == "PATCH" {
            return Some(save_form(request, api, name));
        }
    }
    if request.method == "DELETE" {
        if let Some(name) = delete_target(&request.path) {
            return Some(super::api_auth::with_session(
                request,
                api,
                Role::Operator,
                |api, current| delete_app(api, current, name, request),
            ));
        }
    }
    None
}

pub(super) fn palette(request: &Request, api: &Api) -> Response {
    super::api_auth::with_session(request, api, Role::Viewer, |api, current| {
        Response::json(200, crate::handler::palette::search(api, current, request))
    })
}

pub(super) fn deploy_form(request: &Request, api: &Api) -> Response {
    super::api_auth::with_role(request, api, Role::Operator, deploy_form_body)
}

fn deploy_form_body(api: &Api) -> Response {
    let _ = api;
    let blank = crate::appform::AppForm::blank();
    let profiles: Vec<_> = platform_domain::Profile::ALL
        .iter()
        .map(|profile| {
            serde_json::json!({
                "name": profile.label(),
                "label": profile.label(),
                "floor_mib": profile.mem_floor_mib(),
            })
        })
        .collect();
    Response::json(
        200,
        serde_json::json!({
            "blank": blank,
            "profiles": profiles,
            "kinds": ["web", "service", "job"],
            "healths": ["http", "tcp", "none"],
            "max_members": crate::handler::deploy_wizard::BATCH_CAP,
        })
        .to_string(),
    )
}

pub(super) fn create_deployment(request: &Request, api: &Api) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        create_deployment_body(api, request)
    })
}

fn create_deployment_body(api: &Api, request: &Request) -> Response {
    let body: CreateDeploymentBody = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if body.members.len() > crate::handler::deploy_wizard::BATCH_CAP {
        return Response::error(
            400,
            &format!(
                "A deployment can hold at most {} apps.",
                crate::handler::deploy_wizard::BATCH_CAP
            ),
        );
    }
    let deployment = body.deployment.trim().to_string();
    let rows: Vec<_> = body
        .members
        .into_iter()
        .enumerate()
        .map(
            |(index, member)| crate::handler::deploy_wizard::SubmittedRow {
                index,
                preset: member.preset,
                form: member.form,
                env_text: member.env_text,
            },
        )
        .collect();
    let rows: Vec<_> = rows
        .into_iter()
        .map(|mut row| {
            row.form.deployment.clone_from(&deployment);
            row
        })
        .collect();
    let actor = match crate::handler::auth::session(api, request) {
        Some(session) => session.account.username,
        None => return Response::error(401, "sign in required"),
    };
    match crate::handler::deploy_wizard::create_deployment(api, &actor, &deployment, &rows) {
        Ok((deployment, count)) => Response::json(
            201,
            serde_json::json!({ "deployment": deployment, "apps": count }).to_string(),
        ),
        Err(problems) => Response::error_with_fields(
            400,
            "The deployment was not created.",
            &problems.into_iter().collect(),
        ),
    }
}

#[derive(serde::Deserialize)]
struct CreateDeploymentBody {
    deployment: String,
    members: Vec<MemberBody>,
}

#[derive(serde::Deserialize)]
struct MemberBody {
    #[serde(default)]
    preset: String,
    form: crate::appform::AppForm,
    #[serde(default)]
    env_text: String,
}

pub(super) fn deployment_action_target(path: &str) -> Option<(&str, &'static str)> {
    let rest = path.strip_prefix("/api/deployments/")?;
    let (name, action) = rest.rsplit_once('/')?;
    if name.is_empty() {
        return None;
    }
    match action {
        "start" => Some((name, "start")),
        "stop" => Some((name, "stop")),
        _ => None,
    }
}

pub(super) fn deployment_action_api(api: &Api, name: &str, action: &str) -> Response {
    use crate::runtime::activation::DeploymentAction;
    // The declared spec, not the state file: ordering needs `links`.
    let declared: Vec<platform_domain::App> = crate::handler::declared_apps(api)
        .unwrap_or_default()
        .into_iter()
        .filter(|app| app.deployment_name() == Some(name))
        .collect();
    let members: Vec<&platform_domain::App> = declared.iter().collect();
    let action = if action == "start" {
        DeploymentAction::Start
    } else {
        DeploymentAction::Stop
    };
    let node = crate::runtime::activation::Systemd;
    let mut trace = crate::trace::Trace::begin(
        format!("deployment {} {name}", action.as_systemctl()),
        crate::unix_now(),
    );
    let outcome =
        crate::runtime::workloads::control_deployment(&node, name, &members, action, &mut trace);
    let _ = trace.step("refresh", || {
        crate::reconcile::Reconcile::for_api(api).refresh_status()
    });
    api.record_trace(if outcome.is_ok() {
        trace.finish()
    } else {
        trace.finish_failed()
    });
    match outcome {
        Ok(()) => Response::json(
            200,
            serde_json::json!({ "deployment": name, "action": action.as_systemctl() }).to_string(),
        ),
        Err(e) => Response::error(500, &format!("{name}: {e}")),
    }
}

fn env_target(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/apps/")?;
    let name = rest.strip_suffix("/env")?;
    (!name.is_empty() && !name.contains('/')).then_some(name)
}

pub(super) fn backup_now(request: &Request, api: &Api, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        match crate::handler::run_backup(api, name) {
            Ok(notice) => Response::json(200, serde_json::json!({ "notice": notice }).to_string()),
            Err(error) => Response::error(400, &error),
        }
    })
}

fn backup_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")?
        .strip_suffix("/backup")
        .filter(|name| !name.is_empty() && !name.contains('/'))
}

fn form_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")?
        .strip_suffix("/form")
        .filter(|name| !name.is_empty() && !name.contains('/'))
}

fn app_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")
        .filter(|name| !name.is_empty() && !name.contains('/'))
}

fn delete_target(path: &str) -> Option<&str> {
    path.strip_prefix("/api/apps/")
        .filter(|name| !name.is_empty() && !name.contains('/'))
}

fn env_route(request: &Request, api: &Api, name: &str) -> Response {
    if platform_domain::Name::new(name).is_err() {
        return Response::error(400, "invalid app name");
    }
    match request.method.as_str() {
        "GET" => super::api_auth::with_session(request, api, Role::Operator, |api, _| {
            let content = crate::runtime::envfiles::read(&api.env_root(), name);
            Response::json(200, serde_json::json!({ "content": content }).to_string())
        }),
        "PUT" | "POST" => {
            super::api_auth::with_session(request, api, Role::Operator, |api, current| {
                #[derive(serde::Deserialize)]
                struct Body {
                    content: String,
                }
                let body: Body = match request.json() {
                    Ok(body) => body,
                    Err(response) => return response,
                };
                match super::apps::write_secrets(
                    api,
                    &current.account.username,
                    name,
                    &body.content,
                ) {
                    Ok(()) => Response::json(200, serde_json::json!({ "saved": true }).to_string()),
                    Err(error) => Response::error(400, &error),
                }
            })
        }
        _ => Response::error(405, "method not allowed"),
    }
}

fn delete_app(api: &Api, current: &Session, name: &str, request: &Request) -> Response {
    #[derive(serde::Deserialize)]
    struct Body {
        #[serde(default)]
        confirm: String,
    }
    let body: Body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if body.confirm != name {
        return Response::error(
            400,
            &format!("To delete {name}, send {{\"confirm\":\"{name}\"}}."),
        );
    }
    match super::apps::delete_app(api, &current.account.username, name) {
        Ok(()) => Response::json(200, serde_json::json!({ "deleted": name }).to_string()),
        Err(error) => Response::error(400, &error),
    }
}

pub(super) fn edit_form(request: &Request, api: &Api, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        let raw = match api.repo().and_then(|repo| repo.read()) {
            Ok(raw) => raw,
            Err(error) => return Response::server_error(error),
        };
        let apps = match platform_domain::parse(&raw) {
            Ok(apps) => apps,
            Err(error) => return Response::error(400, &error.to_string()),
        };
        let Some(app) = apps.iter().find(|app| app.name.as_str() == name) else {
            return Response::error(404, &format!("no app named {name}"));
        };
        Response::json(
            200,
            serde_json::json!({ "form": crate::appform::AppForm::from_app(app) }).to_string(),
        )
    })
}

pub(super) fn save_form(request: &Request, api: &Api, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, current| {
        #[derive(serde::Deserialize)]
        struct Body {
            form: crate::appform::AppForm,
        }
        let body: Body = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        match super::apps::update_app(api, &current.account.username, name, &body.form) {
            Ok(()) => Response::json(200, serde_json::json!({ "saved": name }).to_string()),
            Err(error) => match error {
                crate::handler::apps::EditError::Invalid(problems) => {
                    let fields = problems
                        .0
                        .iter()
                        .map(|problem| (problem.field.clone(), problem.message.clone()))
                        .collect::<std::collections::BTreeMap<_, _>>();
                    Response::error_with_fields(400, "The app was not saved.", &fields)
                }
                other => Response::error(400, &other.to_string()),
            },
        }
    })
}

pub(super) fn backups(request: &Request, api: &Api) -> Response {
    super::api_auth::with_session(request, api, Role::Viewer, |api, _| {
        let plans = match crate::handler::load_plans(api) {
            Ok(plans) => plans,
            Err(error) => return Response::server_error(error),
        };
        let state = match api.store.load(&api.state_path()) {
            Ok(state) => state,
            Err(error) => return Response::server_error(error),
        };
        let rows: Vec<_> = plans
            .iter()
            .map(|plan| {
                serde_json::json!({
                    "workload": plan.name,
                    "hour": plan.hour,
                    "keep": plan.keep,
                    "volumes": plan.volumes,
                    "last_run": state.backups.get(&plan.name).copied(),
                    "archives": super::deployments::count_archives(
                        &api.backups_root(),
                        &plan.name,
                    ),
                })
            })
            .collect();
        Response::json(200, serde_json::json!({ "rows": rows }).to_string())
    })
}
