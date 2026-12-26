use crate::auth::Role;
use crate::context::Api;
use crate::handler::api_auth::with_session;
use crate::handler::deploy_wizard::BATCH_CAP;
use crate::transport::{Request, Response};
use platform_domain::compose::{import_compose, MAX_COMPOSE_BYTES};

#[derive(serde::Deserialize)]
struct ImportComposeBody {
    yaml: String,
    #[serde(default)]
    deployment: Option<String>,
}

pub fn import(api: &Api, request: &Request) -> Response {
    with_session(request, api, Role::Operator, |api, _| {
        let body: ImportComposeBody = match request.json() {
            Ok(body) => body,
            Err(response) => return response,
        };
        if body.yaml.len() > MAX_COMPOSE_BYTES {
            return Response::error(
                400,
                &format!("Compose YAML exceeds {MAX_COMPOSE_BYTES} bytes"),
            );
        }
        let fleet = match api.fleet() {
            Ok(fleet) => fleet,
            Err(error) => return Response::error(400, &error),
        };
        let mut used_ports: Vec<u16> = fleet.apps.iter().map(|app| app.port.get()).collect();
        if let Ok(table) = crate::runtime::Ports::load(&api.ports_tbl_path()) {
            used_ports.extend(table.values());
        }
        used_ports.sort_unstable();
        used_ports.dedup();
        let existing_names: Vec<String> = fleet
            .apps
            .iter()
            .map(|app| app.name.to_string())
            .collect();
        let deployment = body.deployment.as_deref().unwrap_or("");
        let result = import_compose(
            &body.yaml,
            deployment,
            &used_ports,
            &existing_names,
            &api.config.dns.suffix,
            BATCH_CAP,
        );
        Response::json(200, serde_json::to_string(&result).unwrap_or_default())
    })
}
