use crate::auth::Role;
use crate::context::{Api, Session};
use crate::transport::{Request, Response};

pub(super) fn palette(api: &Api, request: &Request) -> Response {
    super::api_auth::with_session(request, api, Role::Viewer, |api, current| {
        Response::json(200, crate::handler::palette::search(api, current, request))
    })
}

pub(super) fn deploy_form(api: &Api, request: &Request) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |_, _| {
        let blank = crate::handler::appform::AppForm::blank();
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
    })
}

pub(super) fn create_deployment(api: &Api, request: &Request) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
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
    })
}

#[derive(serde::Deserialize)]
struct CreateDeploymentBody {
    deployment: String,
    members: Vec<MemberBody>,
}

#[derive(serde::Deserialize)]
struct MemberBody {
    form: crate::handler::appform::AppForm,
    #[serde(default)]
    env_text: String,
}

pub(super) fn deployment_action_api(api: &Api, name: &str, action: &str) -> Response {
    use crate::runtime::activation::DeploymentAction;

    let action = if action == "start" {
        DeploymentAction::Start
    } else {
        DeploymentAction::Stop
    };
    match crate::handler::deployments::act(api, name, action) {
        Ok(()) => Response::json(
            200,
            serde_json::json!({ "deployment": name, "action": action.as_systemctl() }).to_string(),
        ),
        Err(e) => Response::error(500, &format!("{name}: {e}")),
    }
}

pub(super) fn backup_now(api: &Api, request: &Request, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        match crate::handler::run_backup(api, name) {
            Ok(notice) => Response::json(200, serde_json::json!({ "notice": notice }).to_string()),
            Err(error) => Response::error(400, &error),
        }
    })
}

pub(super) fn env_route(api: &Api, request: &Request, name: &str) -> Response {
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

pub(super) fn delete_app(api: &Api, current: &Session, name: &str, request: &Request) -> Response {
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

pub(super) fn edit_form(api: &Api, request: &Request, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        let apps = match api.parsed_spec() {
            Ok(apps) => apps,
            Err(message) => return Response::error(400, &message),
        };
        let Some(app) = apps.iter().find(|app| app.name.as_str() == name) else {
            return Response::error(404, &format!("no app named {name}"));
        };
        Response::json(
            200,
            serde_json::json!({ "form": crate::handler::appform::AppForm::from_app(app) })
                .to_string(),
        )
    })
}

pub(super) fn save_form(api: &Api, request: &Request, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, current| {
        #[derive(serde::Deserialize)]
        struct Body {
            form: crate::handler::appform::AppForm,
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

pub(super) fn backups(api: &Api, request: &Request) -> Response {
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
                    "archives": crate::runtime::backup::count_archives(
                        &api.backups_root(),
                        &plan.name,
                    ),
                })
            })
            .collect();
        Response::json(200, serde_json::json!({ "rows": rows }).to_string())
    })
}
