use crate::auth::Role;
use crate::context::Api;
use crate::handler::apps::{audit_record, reconcile_in_background, write_spec};
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};
use platform_domain::App;
use std::collections::BTreeMap;

use super::{check_existing, submitted_rows, SubmittedRow};

pub fn create(api: &Api, request: &Request) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };
    let form = request.form_map();
    let deployment = form
        .get("deployment")
        .cloned()
        .unwrap_or_default()
        .trim()
        .to_string();
    let rows = submitted_rows(&form, &deployment);
    match create_deployment(api, &current.account.username, &deployment, &rows) {
        Ok((deployment, count)) => {
            let noun = if count == 1 { "app" } else { "apps" };
            let target = format!("/apps#deploy-{deployment}");
            Response::redirect(&crate::handler::urls::with_flash(
                &target,
                Some(&format!("Deployed {deployment} with {count} {noun}.")),
                None,
            ))
        }
        Err(problems) => {
            let first = problems.first().map_or_else(
                || "The deployment was not created.".to_string(),
                |(_, message)| message.clone(),
            );
            Response::redirect(&crate::handler::urls::with_flash(
                "/deployments/new",
                None,
                Some(&first),
            ))
        }
    }
}

fn write_secrets(api: &Api, batch: &[(usize, App)], rows: &[SubmittedRow]) -> Result<(), String> {
    for (index, app) in batch {
        let Some(row) = rows.iter().find(|row| row.index == *index) else {
            continue;
        };
        if row.env_text.trim().is_empty() {
            continue;
        }
        crate::runtime::envfiles::write(&api.env_root(), app.name.as_str(), &row.env_text)
            .map_err(|e| format!("{}: {e}", app.name))?;
    }
    Ok(())
}

pub fn create_deployment(
    api: &Api,
    actor: &str,
    deployment: &str,
    rows: &[SubmittedRow],
) -> Result<(String, usize), Vec<(String, String)>> {
    create_deployment_with_routes(api, actor, deployment, rows, &[])
}

pub fn create_deployment_with_routes(
    api: &Api,
    actor: &str,
    deployment: &str,
    rows: &[SubmittedRow],
    new_routes: &[platform_domain::RouteSource],
) -> Result<(String, usize), Vec<(String, String)>> {
    let mut problems = BTreeMap::new();
    if deployment.is_empty() {
        problems.insert(
            "deployment".to_string(),
            "deployment name is required".to_string(),
        );
    } else if platform_domain::Name::new(deployment).is_err() {
        problems.insert(
            "deployment".to_string(),
            format!("deployment {deployment:?} is not a valid name"),
        );
    }
    let mut batch: Vec<(usize, App)> = Vec::new();
    for row in rows {
        if row.form.is_blank() {
            continue;
        }
        let mut form = row.form.clone();
        if !row.env_text.trim().is_empty() {
            form.env_file = true;
        }
        match form.to_app() {
            Ok(app) => batch.push((row.index, app)),
            Err(errors) => {
                for error in errors.0 {
                    problems.insert(
                        format!("members[{}].{}", row.index, error.field),
                        error.message,
                    );
                }
            }
        }
    }
    let spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((spec, mut fleet)) = check_existing(api, deployment, &batch, &mut problems) else {
        return Err(problems.into_iter().collect());
    };
    if !problems.is_empty() {
        return Err(problems.into_iter().collect());
    }
    for route in new_routes {
        let Some((_, target)) = batch.iter().find(|(_, app)| app.name == route.name) else {
            return Err(vec![(
                "routes".to_string(),
                format!(
                    "route {} does not target an app in this deployment",
                    route.name
                ),
            )]);
        };
        if !target.kind.serves_traffic() {
            return Err(vec![(
                "routes".to_string(),
                format!(
                    "{} is a {} app and cannot have a public route",
                    target.name,
                    target.kind.label()
                ),
            )]);
        }
        if let Some(pos) = fleet.routes.iter().position(|r| r.name == route.name) {
            fleet.routes[pos] = route.clone();
        } else {
            fleet.routes.push(route.clone());
        }
    }
    let names: Vec<String> = batch.iter().map(|(_, app)| app.name.to_string()).collect();
    let mut apps = fleet.apps.clone();
    apps.extend(batch.iter().map(|(_, app)| app.clone()));
    let config = api.config();
    if let Err(error) = write_spec(
        &spec,
        &apps,
        &fleet,
        config.policy.fleet,
        config.policy.projects,
    ) {
        return Err(vec![("form".to_string(), error.to_string())]);
    }
    drop(spec_guard);
    audit_record(
        api,
        actor,
        "created deployment",
        deployment,
        Some(&names.join(", ")),
    );
    write_secrets(api, &batch, rows).map_err(|error| {
        vec![(
            "secrets".to_string(),
            format!("{deployment} was created, but its secrets could not be saved: {error}."),
        )]
    })?;
    reconcile_in_background(api);
    Ok((deployment.to_string(), names.len()))
}
