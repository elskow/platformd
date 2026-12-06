use crate::context::Api;
use crate::handler::auth::require_page_csrf;
use crate::runtime::workloads::StateError;
use crate::transport::{Request, Response};
use platform_domain::Name;
use std::fmt::Write as _;

pub(crate) fn retry_workload(api: &Api, request: &Request, raw_name: &str) -> Response {
    if let Err(response) = require_page_csrf(api, request, crate::auth::Role::Operator) {
        return response;
    }
    let target = crate::handler::safe_next(request, &crate::handler::urls::app_detail(raw_name));
    let name = match Name::new(raw_name) {
        Ok(name) => name,
        Err(e) => {
            return Response::redirect(&crate::handler::urls::with_flash(
                &target,
                None,
                Some(&e.to_string()),
            ))
        }
    };
    match crate::reconcile::Reconcile::for_api(api).retry(&name) {
        Ok(true) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            Some(&format!("Retrying {name}.")),
            None,
        )),
        Ok(false) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&format!("{name} is not failed; nothing to retry.")),
        )),
        Err(e) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&e.to_string()),
        )),
    }
}

pub(crate) fn load_plans(api: &Api) -> Result<Vec<crate::runtime::backup::BackupPlan>, String> {
    let fleet = api.fleet()?;
    Ok(crate::runtime::backup::plans(fleet.apps.iter().cloned()))
}

pub(crate) fn restore_workload(api: &Api, request: &Request, name: &str) -> Response {
    if let Err(response) = require_page_csrf(api, request, crate::auth::Role::Operator) {
        return response;
    }
    let target = crate::handler::safe_next(request, &crate::handler::urls::app_detail(name));
    let parsed = match Name::new(name) {
        Ok(parsed) => parsed,
        Err(e) => {
            return Response::redirect(&crate::handler::urls::with_flash(
                &target,
                None,
                Some(&e.to_string()),
            ))
        }
    };
    match crate::reconcile::Reconcile::for_api(api).restore_units(&parsed) {
        Ok(_) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            Some(&format!("Restored {name} from its last good units.")),
            None,
        )),
        Err(e) => Response::redirect(&crate::handler::urls::with_flash(&target, None, Some(&e))),
    }
}

pub(crate) fn run_backup(api: &Api, name: &str) -> Result<String, String> {
    let plan = load_plans(api)?
        .into_iter()
        .find(|plan| plan.name == name)
        .ok_or_else(|| format!("{name} has no backup block."))?;
    let root = api.backups_root();
    let run = crate::runtime::backup::run(&plan, &root, crate::unix_now());
    match (run.archive, run.error) {
        (Some(_), _) => {
            api.store
                .update(&api.state_path(), |state| {
                    state.backups.insert(plan.name.clone(), crate::unix_now());
                    Ok::<(), StateError>(())
                })
                .map_err(|e| e.to_string())?;
            let mut notice = format!("Backed up {}.", plan.name);
            if run.pruned > 0 {
                let plural = if run.pruned == 1 { "" } else { "s" };
                let _ = write!(notice, " {} old archive{plural} removed.", run.pruned);
            }
            Ok(notice)
        }
        (None, Some(error)) => Err(error),
        (None, None) => Err("nothing to do".to_string()),
    }
}

pub(crate) fn backup_now(api: &Api, request: &Request, name: &str) -> Response {
    if let Err(response) = require_page_csrf(api, request, crate::auth::Role::Operator) {
        return response;
    }
    let target = crate::handler::safe_next(request, crate::handler::urls::BACKUPS);
    match run_backup(api, name) {
        Ok(notice) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            Some(&notice),
            None,
        )),
        Err(error) => Response::redirect(&crate::handler::urls::with_flash(
            &target,
            None,
            Some(&error),
        )),
    }
}

pub(crate) fn declared_apps(api: &Api) -> Option<Vec<platform_domain::App>> {
    api.fleet().ok().map(|fleet| fleet.apps.clone())
}

pub(crate) fn declared_names(api: &Api) -> Option<Vec<platform_domain::Name>> {
    api.fleet()
        .ok()
        .map(|fleet| fleet.apps.iter().map(|app| app.name.clone()).collect())
}
