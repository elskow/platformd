use crate::auth::Role;
use crate::context::{Api, Session};
use crate::handler::http::RequestView;
use crate::transport::{Request, RequestInfo, Response};

pub(super) fn palette(api: &Api, request: &RequestView<'_>) -> Response {
    match crate::handler::auth::require_api_role(api, request, Role::Viewer) {
        Ok(role) => {
            api.note_read();
            Response::json(200, crate::handler::palette::search(api, role, request))
        }
        Err(response) => response,
    }
}

struct SpecContext {
    existing_apps: Vec<serde_json::Value>,
    existing_deployments: Vec<String>,
}

fn spec_context(api: &Api, exclude_app: Option<&str>) -> SpecContext {
    let fleet = api.fleet();
    let apps: &[platform_domain::App] = fleet.as_ref().map_or(&[], |fleet| fleet.apps.as_slice());

    let mut existing_deployments: Vec<String> = apps
        .iter()
        .filter_map(|app| app.deployment_name().map(ToString::to_string))
        .chain(
            fleet
                .as_ref()
                .map_or(&[][..], |fleet| fleet.projects.as_slice())
                .iter()
                .map(|project| project.name.to_string()),
        )
        .collect();
    existing_deployments.sort_unstable();
    existing_deployments.dedup();

    let mut existing_apps: Vec<(String, Option<String>)> = apps
        .iter()
        .filter(|app| exclude_app != Some(app.name.as_str()))
        .map(|app| {
            (
                app.name.to_string(),
                app.deployment_name().map(ToString::to_string),
            )
        })
        .collect();
    existing_apps.sort_by(|a, b| a.0.cmp(&b.0));

    let existing_apps = existing_apps
        .into_iter()
        .map(|(name, deployment)| serde_json::json!({ "name": name, "deployment": deployment }))
        .collect();

    SpecContext {
        existing_apps,
        existing_deployments,
    }
}

pub(super) fn deploy_form(api: &Api, request: &impl RequestInfo) -> Response {
    super::api_auth::with_session_read(request, api, Role::Operator, |api| {
        let blank = crate::handler::appform::AppForm::blank();
        let context = spec_context(api, None);
        let config = api.config();
        Response::json(
            200,
            serde_json::json!({
                "blank": blank,
                "kinds": ["web", "service", "job"],
                "healths": ["http", "tcp", "none"],
                "max_members": crate::handler::deploy_wizard::BATCH_CAP,
                "dns_suffix": config.dns.suffix,
                "enforce_limits": config.policy.fleet.enforce_limits,
                "scale_to_zero": config.policy.sleep.enabled,
                "existing_apps": context.existing_apps,
                "existing_deployments": context.existing_deployments,
            })
            .to_string(),
        )
    })
}

pub(super) fn resolve_image(api: &Api, request: &Request) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        #[derive(serde::Deserialize)]
        struct Body {
            image: String,
        }
        let body: Body = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        match crate::handler::images::resolve_ref(api, &body.image) {
            Ok(pinned) => Response::json(200, serde_json::json!({ "pinned": pinned }).to_string()),
            Err(error) => Response::error(422, &error),
        }
    })
}

pub(super) fn restore_app(api: &Api, request: &Request, raw_name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, current| {
        let name = match platform_domain::Name::new(raw_name) {
            Ok(name) => name,
            Err(e) => return Response::error(400, &e.to_string()),
        };
        match crate::reconcile::Reconcile::for_api(api).restore_units(&name) {
            Ok(_) => {
                super::apps::audit_record(
                    api,
                    &current.account.username,
                    "restored units",
                    name.as_str(),
                    None,
                );
                Response::json(
                    200,
                    serde_json::json!({
                        "restored": true,
                        "name": name.as_str(),
                        "notice": format!("Restored {} from its last good units.", name),
                    })
                    .to_string(),
                )
            }
            Err(error) => Response::error(400, &error),
        }
    })
}

pub(super) fn create_deployment(api: &Api, request: &Request) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, current| {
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
        let actor = &current.account.username;
        let mut parsed_routes = Vec::with_capacity(body.routes.len());
        for route in body.routes {
            let name = match platform_domain::Name::new(route.name.trim()) {
                Ok(name) => name,
                Err(error) => {
                    return Response::error(400, &format!("route name: {error}"));
                }
            };
            let host = match route
                .host
                .as_deref()
                .map(str::trim)
                .filter(|h| !h.is_empty())
            {
                Some(raw_host) => match platform_domain::Host::new(raw_host) {
                    Ok(host) => Some(host),
                    Err(error) => {
                        return Response::error(400, &format!("route host: {error}"));
                    }
                },
                None => None,
            };
            parsed_routes.push(platform_domain::RouteSource {
                name,
                host,
                disabled: route.disabled,
            });
        }
        match crate::handler::deploy_wizard::create_deployment_with_routes(
            api,
            actor,
            &deployment,
            &rows,
            &parsed_routes,
        ) {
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
struct RouteInput {
    name: String,
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    disabled: bool,
}

#[derive(serde::Deserialize)]
struct CreateDeploymentBody {
    deployment: String,
    members: Vec<MemberBody>,
    #[serde(default)]
    routes: Vec<RouteInput>,
}

#[derive(serde::Deserialize)]
struct MemberBody {
    form: crate::handler::appform::AppForm,
    #[serde(default)]
    env_text: String,
}

pub(super) fn deployment_action_api(api: &Api, actor: &str, name: &str, action: &str) -> Response {
    use crate::runtime::activation::DeploymentAction;

    if action == "restart" {
        return match crate::handler::deployments::restart(api, actor, name) {
            Ok(()) => Response::json(
                200,
                serde_json::json!({ "deployment": name, "action": "restart" }).to_string(),
            ),
            Err(e) => Response::error(500, &format!("{name}: {e}")),
        };
    }

    let action = if action == "start" {
        DeploymentAction::Start
    } else {
        DeploymentAction::Stop
    };
    match crate::handler::deployments::act(api, actor, name, action) {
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
                    Ok(restarted) => Response::json(
                        200,
                        serde_json::json!({ "saved": true, "restarted": restarted }).to_string(),
                    ),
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
    match super::apps::delete_app_typed(api, &current.account.username, name) {
        Ok(()) => Response::json(200, serde_json::json!({ "deleted": name }).to_string()),
        Err(error @ crate::handler::apps::EditError::ManagedByProject { .. }) => {
            Response::error(409, &error.to_string())
        }
        Err(error) => Response::error(400, &error.to_string()),
    }
}

pub(super) fn delete_deployment(api: &Api, request: &Request, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, current| {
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
                &format!("To delete the deployment {name}, send {{\"confirm\":\"{name}\"}}."),
            );
        }
        match super::apps::delete_deployment(api, &current.account.username, name) {
            Ok(apps) => Response::json(
                200,
                serde_json::json!({ "deleted": name, "apps": apps }).to_string(),
            ),
            Err(error @ crate::handler::apps::EditError::ManagedByProject { .. }) => {
                Response::error(409, &error.to_string())
            }
            Err(error) => Response::error(400, &error.to_string()),
        }
    })
}

pub(super) fn edit_form(api: &Api, request: &Request, name: &str) -> Response {
    super::api_auth::with_session(request, api, Role::Operator, |api, _| {
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(message) => return Response::error(400, &message),
        };
        let Some(app) = fleet.apps.iter().find(|app| app.name.as_str() == name) else {
            return Response::error(404, &format!("no app named {name}"));
        };
        let project = match fleet.origins.get(&app.name) {
            Some(crate::runtime::projects::Origin::Project(project)) => Some(project.clone()),
            _ => None,
        };
        let context = spec_context(api, Some(name));
        let config = api.config();
        let mut body = serde_json::json!({
            "form": crate::handler::appform::AppForm::from_app(app),
            "existing_apps": context.existing_apps,
            "existing_deployments": context.existing_deployments,
            "enforce_limits": config.policy.fleet.enforce_limits,
            "scale_to_zero": config.policy.sleep.enabled,
        });
        if let Some(project) = project {
            body["project"] = serde_json::json!(project);
        }
        Response::json(200, body.to_string())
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
            Err(error @ crate::handler::apps::EditError::ManagedByProject { .. }) => {
                Response::error(409, &error.to_string())
            }
            Err(error) => match error {
                crate::handler::apps::EditError::Invalid(problems) => {
                    let detail = problems.to_string();
                    let message = if detail.is_empty() {
                        "The app was not saved."
                    } else {
                        detail.as_str()
                    };
                    let fields = problems
                        .0
                        .iter()
                        .map(|problem| (problem.field.clone(), problem.message.clone()))
                        .collect::<std::collections::BTreeMap<_, _>>();
                    Response::error_with_fields(400, message, &fields)
                }
                other => Response::error(400, &other.to_string()),
            },
        }
    })
}

#[derive(serde::Serialize)]
struct BackupsResponse<'a> {
    rows: Vec<BackupRow<'a>>,
}

#[derive(serde::Serialize)]
struct BackupRow<'a> {
    workload: &'a str,
    hour: u8,
    keep: u32,
    volumes: Vec<&'a str>,
    last_run: Option<u64>,
    archives: usize,
}

pub(super) fn backups(api: &Api, request: &impl crate::transport::RequestInfo) -> Response {
    super::api_auth::with_session_read(request, api, Role::Viewer, |api| {
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(error) => return Response::server_error(error),
        };
        let state = match api.store.load_shared(api.state_path_ref()) {
            Ok(state) => state,
            Err(error) => return Response::server_error(error),
        };
        let root = &api.dirs.backups;
        let rows: Vec<BackupRow<'_>> = fleet
            .apps
            .iter()
            .filter_map(|app| {
                let backup = app.backup.as_ref()?;
                Some(BackupRow {
                    workload: app.name.as_str(),
                    hour: backup.hour,
                    keep: backup.keep,
                    volumes: app
                        .volumes
                        .iter()
                        .map(|volume| volume.name.as_str())
                        .collect(),
                    last_run: state.backups.get(app.name.as_str()).copied(),
                    archives: crate::runtime::backup::count_archives(root, app.name.as_str()),
                })
            })
            .collect();
        match serde_json::to_string(&BackupsResponse { rows }) {
            Ok(body) => Response::json(200, body),
            Err(error) => Response::server_error(error),
        }
    })
}
