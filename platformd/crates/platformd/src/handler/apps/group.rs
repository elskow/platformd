use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};
use platform_domain::assign_deployment;

use super::{audit_record, parse_fleet, reconcile_in_background, spec_read_error, write_spec};

pub fn group(api: &Api, request: &Request) -> Response {
    let current = match require_page_csrf(api, request, Role::Operator) {
        Ok(current) => current,
        Err(response) => return response,
    };

    let target = request.form("deployment").unwrap_or_default();
    let selected = request.form_values("apps");

    match move_apps(api, &current.account.username, &target, &selected) {
        Ok((target, moved)) => {
            let notice = grouped_notice(&target, moved);
            Response::redirect(&crate::handler::urls::with_flash(
                &format!("/apps#deploy-{target}"),
                Some(&notice),
                None,
            ))
        }
        Err(error) => back(request, Some(&error)),
    }
}

pub fn move_apps(
    api: &Api,
    actor: &str,
    target: &str,
    selected: &[String],
) -> Result<(String, usize), String> {
    let target = platform_domain::Name::new(target.trim().to_string()).map_err(|_| {
        "That deployment name is not valid. Use lowercase letters, numbers, and dashes.".to_string()
    })?;

    if selected.is_empty() {
        return Err("Select at least one app to group.".to_string());
    }

    let _spec_guard = api
        .spec_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let spec = api.spec_file();
    let raw = spec.read().map_err(|e| spec_read_error(&e))?;

    let fleet = parse_fleet(&raw).map_err(|e| e.to_string())?;
    let merged_origins = api.fleet().ok().map(|merged| merged.origins.clone());
    let mut apps = fleet.apps.clone();
    let mut names = Vec::new();

    for value in selected {
        let name = platform_domain::Name::new(value.clone())
            .map_err(|_| "Select at least one app to group.".to_string())?;
        if let Some(project) = merged_origins
            .as_ref()
            .and_then(|origins| origins.get(&name))
            .and_then(crate::runtime::projects::Origin::project_name)
        {
            return Err(super::project_owned_error(value, project).to_string());
        }
        if !apps.iter().any(|app| app.name == name) {
            return Err(format!("{name} is no longer declared."));
        }
        names.push(name);
    }

    assign_deployment(&mut apps, &names, &target);

    let config = api.config();
    write_spec(
        &spec,
        &apps,
        &fleet,
        config.policy.fleet,
        config.policy.projects,
    )
    .map_err(|error| error.to_string())?;

    let joined = names
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    audit_record(
        api,
        actor,
        "grouped apps into deployment",
        target.as_str(),
        Some(&joined),
    );

    reconcile_in_background(api);

    Ok((target.to_string(), names.len()))
}

pub(super) fn grouped_notice(target: &str, moved: usize) -> String {
    let noun = if moved == 1 { "app" } else { "apps" };
    format!("Grouped {moved} {noun} into {target}.")
}

fn back(request: &Request, error: Option<&str>) -> Response {
    Response::redirect(&crate::handler::urls::with_flash(
        &crate::handler::safe_next(request, crate::handler::urls::APPS),
        None,
        error,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_counts_correctly() {
        assert_eq!(grouped_notice("e2e", 1), "Grouped 1 app into e2e.");
        assert_eq!(grouped_notice("e2e", 3), "Grouped 3 apps into e2e.");
    }
}
