use crate::auth::Role;
use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::transport::{Request, Response};
use platform_domain::App;

use super::{audit_record, parse_apps, reconcile_in_background, repo_read_error, write_commit};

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
            Response::redirect(&crate::urls::with_flash(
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

    let repo = api.repo().map_err(|e| e.to_string())?;
    let raw = repo.read().map_err(|e| repo_read_error(&e))?;

    let mut apps = parse_apps(&raw).map_err(|e| e.to_string())?;
    let mut names = Vec::new();

    for value in selected {
        let name = platform_domain::Name::new(value.clone())
            .map_err(|_| "Select at least one app to group.".to_string())?;
        if !apps.iter().any(|app| app.name == name) {
            return Err(format!("{name} is no longer declared."));
        }
        names.push(name);
    }

    assign(&mut apps, &names, &target);

    let noun = if names.len() == 1 { "app" } else { "apps" };
    let message = format!("group {} {noun} into {target}", names.len());
    write_commit(&repo, &apps, &message, api.config.policy.fleet)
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

fn assign(apps: &mut [App], names: &[platform_domain::Name], target: &platform_domain::Name) {
    for app in apps {
        if names.contains(&app.name) {
            app.deployment = Some(target.clone());
        }
    }
}

fn back(request: &Request, error: Option<&str>) -> Response {
    Response::redirect(&crate::urls::with_flash(
        &crate::handler::safe_next(request, crate::urls::APPS),
        None,
        error,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<App> {
        let raw = r"
apps:
  - name: e2e-web
    profile: generic
    image: example.com/a:1@sha256:1111111111111111111111111111111111111111111111111111111111111111
    port: 8101
    mem: 256MiB
  - name: e2e-db
    kind: service
    health: tcp
    profile: generic
    image: example.com/a:1@sha256:1111111111111111111111111111111111111111111111111111111111111111
    port: 5432
    mem: 256MiB
  - name: loose-app
    profile: generic
    image: example.com/a:1@sha256:1111111111111111111111111111111111111111111111111111111111111111
    port: 8102
    mem: 256MiB
";
        parse_apps(raw).expect("valid yaml")
    }

    #[test]
    fn assign_moves_selected_apps() {
        let mut apps = apps();
        let names = [
            platform_domain::Name::new("e2e-web").expect("valid"),
            platform_domain::Name::new("e2e-db").expect("valid"),
        ];
        let target = platform_domain::Name::new("e2e").expect("valid");
        assign(&mut apps, &names, &target);
        let deployment = |name: &str| {
            apps.iter()
                .find(|app| app.name.as_str() == name)
                .and_then(|app| app.deployment.as_ref().map(ToString::to_string))
        };
        assert_eq!(deployment("e2e-web").as_deref(), Some("e2e"));
        assert_eq!(deployment("e2e-db").as_deref(), Some("e2e"));
        assert_eq!(deployment("loose-app"), None);
    }

    #[test]
    fn the_notice_counts_correctly() {
        assert_eq!(grouped_notice("e2e", 1), "Grouped 1 app into e2e.");
        assert_eq!(grouped_notice("e2e", 3), "Grouped 3 apps into e2e.");
    }
}
