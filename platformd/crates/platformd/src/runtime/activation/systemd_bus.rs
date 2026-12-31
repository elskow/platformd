use super::port::ActivationError;
use platform_domain::{Name, UnitStatus};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{DynamicType, OwnedObjectPath};

const SYSTEMD_DESTINATION: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";
const SERVICE_INTERFACE: &str = "org.freedesktop.systemd1.Service";
const JOB_TIMEOUT_SECS: u64 = 30;

type UnitEntry = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);

fn connection() -> Result<Connection, ActivationError> {
    let mut guard = CONNECTION.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(connection) = guard.as_ref() {
        return Ok(connection.clone());
    }
    let connection = Connection::session().map_err(activation_error)?;
    *guard = Some(connection.clone());
    Ok(connection)
}

fn reset_connection() {
    let mut guard = CONNECTION.lock().unwrap_or_else(PoisonError::into_inner);
    *guard = None;
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "matches the Result::map_err function pointer signature"
)]
fn activation_error(error: zbus::Error) -> ActivationError {
    if matches!(
        error,
        zbus::Error::InputOutput(_) | zbus::Error::Handshake(_) | zbus::Error::Address(_)
    ) {
        reset_connection();
    }
    ActivationError::Failed {
        stderr: error.to_string(),
    }
}

fn manager_proxy(connection: &Connection) -> Result<Proxy<'static>, ActivationError> {
    zbus::blocking::proxy::Builder::new(connection)
        .destination(SYSTEMD_DESTINATION)
        .map_err(activation_error)?
        .path(SYSTEMD_PATH)
        .map_err(activation_error)?
        .interface(MANAGER_INTERFACE)
        .map_err(activation_error)?
        .cache_properties(CacheProperties::No)
        .build()
        .map_err(activation_error)
}

fn object_proxy(
    connection: &Connection,
    path: String,
    interface: &'static str,
) -> Result<Proxy<'static>, ActivationError> {
    zbus::blocking::proxy::Builder::new(connection)
        .destination(SYSTEMD_DESTINATION)
        .map_err(activation_error)?
        .path(path)
        .map_err(activation_error)?
        .interface(interface)
        .map_err(activation_error)?
        .cache_properties(CacheProperties::No)
        .build()
        .map_err(activation_error)
}

fn is_no_such_unit(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, detail, _) => {
            name.as_str() == "org.freedesktop.systemd1.NoSuchUnit"
                || detail.as_deref().is_some_and(|detail| {
                    detail.contains("not loaded") || detail.contains("not found")
                })
        }
        _ => false,
    }
}

fn unit_name(raw: &str) -> String {
    format!("app-{raw}.service")
}

pub(super) fn unit_for_name(name: &Name) -> String {
    unit_name(name.as_str())
}

fn call_void<B>(proxy: &Proxy<'_>, method: &str, body: &B) -> Result<(), ActivationError>
where
    B: serde::Serialize + DynamicType,
{
    proxy
        .call_method(method, body)
        .map(|_| ())
        .map_err(activation_error)
}

fn job_result(unit: &str, result: &str) -> Result<(), ActivationError> {
    if result == "done" {
        Ok(())
    } else {
        Err(ActivationError::Failed {
            stderr: format!("{unit}: {result}"),
        })
    }
}

fn wait_job(
    signals: zbus::blocking::proxy::SignalIterator<'static>,
    expected: String,
    unit: &str,
) -> Result<(), ActivationError> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("platformd-systemd-job".into())
        .spawn(move || {
            for message in signals {
                let Ok((_id, job, _unit, result)) =
                    message
                        .body()
                        .deserialize::<(u32, OwnedObjectPath, String, String)>()
                else {
                    continue;
                };
                if job.as_str() == expected {
                    let _ = sender.send(result);
                    return;
                }
            }
            let _ = sender.send("disconnected".to_string());
        })
        .map_err(|error| ActivationError::Failed {
            stderr: error.to_string(),
        })?;
    match receiver.recv_timeout(Duration::from_secs(JOB_TIMEOUT_SECS)) {
        Ok(result) => job_result(unit, &result),
        Err(RecvTimeoutError::Timeout) => Err(ActivationError::Timeout(JOB_TIMEOUT_SECS)),
        Err(RecvTimeoutError::Disconnected) => Err(ActivationError::Failed {
            stderr: format!("{unit}: systemd job watcher stopped"),
        }),
    }
}

#[derive(Clone, Copy)]
enum JobWait {
    Wait,
    Ignore,
}

fn call_job(unit: &str, method: &str, wait: JobWait) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    let mut signals = match wait {
        JobWait::Wait => Some(
            manager
                .receive_signal_with_args("JobRemoved", &[(2, unit)])
                .map_err(activation_error)?,
        ),
        JobWait::Ignore => None,
    };
    let job: OwnedObjectPath = manager
        .call(method, &(unit, "replace"))
        .map_err(activation_error)?;
    if let Some(signals) = signals.take() {
        wait_job(signals, job.as_str().to_string(), unit)?;
    }
    Ok(())
}

fn load_unit_path(
    manager: &Proxy<'_>,
    unit: &str,
) -> Result<Option<OwnedObjectPath>, ActivationError> {
    match manager.call("LoadUnit", &(unit,)) {
        Ok(path) => Ok(Some(path)),
        Err(error) if is_no_such_unit(&error) => Ok(None),
        Err(error) => Err(activation_error(error)),
    }
}

fn unit_status(connection: &Connection, manager: &Proxy<'_>, unit: &str) -> Option<UnitStatus> {
    let path = load_unit_path(manager, unit).ok().flatten()?;
    let path = path.as_str().to_string();
    status_from_path(connection, &path, None)
}

fn status_from_path(
    connection: &Connection,
    path: &str,
    active: Option<&str>,
) -> Option<UnitStatus> {
    let unit_proxy = object_proxy(connection, path.to_string(), UNIT_INTERFACE).ok()?;
    let active = match active {
        Some(active) => active.to_string(),
        None => unit_proxy.get_property::<String>("ActiveState").ok()?,
    };
    let freezer: String = unit_proxy.get_property("FreezerState").ok()?;
    let restarts = if active == "active" {
        0
    } else {
        object_proxy(connection, path.to_string(), SERVICE_INTERFACE)
            .ok()
            .and_then(|service| service.get_property::<u32>("NRestarts").ok())
            .unwrap_or(0)
    };
    Some(UnitStatus {
        active: active == "active",
        activating: active == "activating",
        frozen: freezer == "frozen",
        restart_count: restarts,
    })
}

fn list_units(manager: &Proxy<'_>, units: &[String]) -> Option<Vec<UnitEntry>> {
    let result: Result<Vec<UnitEntry>, zbus::Error> = manager.call("ListUnitsByNames", &(units,));
    match result {
        Ok(entries) => Some(entries),
        Err(error) => {
            let _ = activation_error(error);
            None
        }
    }
}

pub(super) fn daemon_reload() -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    call_void(&manager, "Reload", &())
}

pub(super) fn ensure_network() -> Result<(), ActivationError> {
    let unit = format!("{}-network.service", crate::runtime::units::NETWORK);
    call_job(&unit, "StartUnit", JobWait::Wait)
}

pub(super) fn start_unit(name: &Name) -> Result<(), ActivationError> {
    call_job(&unit_for_name(name), "StartUnit", JobWait::Ignore)
}

pub(super) fn restart_unit(name: &Name) -> Result<(), ActivationError> {
    let unit = unit_for_name(name);
    let _ = thaw_unit(name);
    call_job(&unit, "RestartUnit", JobWait::Ignore)
}

pub(super) fn stop_unit(name: &Name) -> Result<(), ActivationError> {
    let unit = unit_for_name(name);
    let _ = thaw_unit(name);
    call_job(&unit, "StopUnit", JobWait::Wait)
}

pub(super) fn reset_failed(name: &Name) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    call_void(&manager, "ResetFailedUnit", &(unit_for_name(name),))
}

pub(super) fn freeze_unit(name: &Name) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    call_void(&manager, "FreezeUnit", &(unit_for_name(name),))
}

pub(super) fn thaw_unit(name: &Name) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    call_void(&manager, "ThawUnit", &(unit_for_name(name),))
}

pub(super) fn reclaim_unit(name: &Name) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    let unit = unit_for_name(name);
    let Some(path) = load_unit_path(&manager, &unit)? else {
        return Ok(());
    };
    let proxy = object_proxy(&connection, path.as_str().to_string(), SERVICE_INTERFACE)?;
    let Ok(group) = proxy.get_property::<String>("ControlGroup") else {
        return Ok(());
    };
    if group.trim().is_empty() {
        return Ok(());
    }
    let path = std::path::Path::new("/sys/fs/cgroup")
        .join(group.trim_start_matches('/'))
        .join("memory.reclaim");
    let _ = std::fs::write(&path, "1G");
    Ok(())
}

pub(super) fn cleanup_legacy(name: &Name) -> Result<(), ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    for unit in [
        format!("app-{name}.socket"),
        format!("app-{name}-bridge.service"),
    ] {
        let _ = call_void(&manager, "ThawUnit", &(unit.as_str(),));
        let _ = call_job(&unit, "StopUnit", JobWait::Wait);
    }
    Ok(())
}

pub(super) fn stop_and_disable(name: &Name) -> Result<(), ActivationError> {
    let _ = cleanup_legacy(name);
    let _ = thaw_unit(name);
    let unit = unit_for_name(name);
    match call_job(&unit, "StopUnit", JobWait::Wait) {
        Ok(()) => Ok(()),
        Err(error) if is_no_such_unit_text(&error) => Ok(()),
        Err(error) => Err(error),
    }
}

fn is_no_such_unit_text(error: &ActivationError) -> bool {
    match error {
        ActivationError::Failed { stderr } => {
            stderr.contains("org.freedesktop.systemd1.NoSuchUnit")
                || stderr.contains("not loaded")
                || stderr.contains("not found")
        }
        ActivationError::Timeout(_) => false,
    }
}

pub(super) fn control_deployment(
    unit: &str,
    action: super::port::DeploymentAction,
) -> Result<(), ActivationError> {
    let method = match action {
        super::port::DeploymentAction::Start => "StartUnit",
        super::port::DeploymentAction::Stop => "StopUnit",
    };
    call_job(unit, method, JobWait::Wait)
}

pub(super) fn start_deployments(deployments: &[String]) -> Vec<(String, ActivationError)> {
    let connection = match connection() {
        Ok(connection) => connection,
        Err(error) => {
            return deployment_errors(deployments, &error);
        }
    };
    let manager = match manager_proxy(&connection) {
        Ok(manager) => manager,
        Err(error) => {
            return deployment_errors(deployments, &error);
        }
    };
    let units: Vec<String> = deployments
        .iter()
        .map(|deployment| format!("deployment-{deployment}.target"))
        .collect();
    let listed = list_units(&manager, &units);
    let states = listed.as_ref().map(|entries| {
        entries
            .iter()
            .map(|entry| (entry.0.as_str(), entry.3.as_str()))
            .collect::<BTreeMap<_, _>>()
    });
    let mut errors = Vec::new();
    for (deployment, unit) in deployments.iter().zip(units) {
        let active = match &states {
            Some(states) => states
                .get(unit.as_str())
                .is_some_and(|state| *state == "active" || *state == "activating"),
            None => load_unit_path(&manager, &unit)
                .ok()
                .flatten()
                .and_then(|path| {
                    object_proxy(&connection, path.as_str().to_string(), UNIT_INTERFACE)
                        .ok()
                        .and_then(|proxy| proxy.get_property::<String>("ActiveState").ok())
                })
                .is_some_and(|state| state == "active" || state == "activating"),
        };
        if active {
            continue;
        }
        if let Err(error) = call_job(&unit, "StartUnit", JobWait::Ignore) {
            errors.push((deployment.clone(), error));
        }
    }
    errors
}

fn deployment_errors(
    deployments: &[String],
    error: &ActivationError,
) -> Vec<(String, ActivationError)> {
    let stderr = error.to_string();
    deployments
        .iter()
        .map(|deployment| {
            (
                deployment.clone(),
                ActivationError::Failed {
                    stderr: stderr.clone(),
                },
            )
        })
        .collect()
}

pub(super) fn inspect(name: &Name) -> Result<UnitStatus, ActivationError> {
    let connection = connection()?;
    let manager = manager_proxy(&connection)?;
    let unit = unit_for_name(name);
    unit_status(&connection, &manager, &unit).ok_or_else(|| ActivationError::Failed {
        stderr: format!("{unit} is not loaded"),
    })
}

pub(super) fn inspect_many(names: &[Name]) -> Vec<(Name, UnitStatus)> {
    if names.is_empty() {
        return Vec::new();
    }
    let Ok(connection) = connection() else {
        return Vec::new();
    };
    let Ok(manager) = manager_proxy(&connection) else {
        return Vec::new();
    };
    let unit_names: Vec<String> = names.iter().map(unit_for_name).collect();
    if let Some(listed) = list_units(&manager, &unit_names) {
        let by_name: BTreeMap<&str, &UnitEntry> = listed
            .iter()
            .map(|entry| (entry.0.as_str(), entry))
            .collect();
        return names
            .iter()
            .filter_map(|name| {
                let unit = unit_for_name(name);
                let entry = by_name.get(unit.as_str())?;
                let status =
                    status_from_path(&connection, entry.6.as_str(), Some(entry.3.as_str()))?;
                Some((name.clone(), status))
            })
            .collect();
    }
    names
        .iter()
        .filter_map(|name| {
            unit_status(&connection, &manager, &unit_for_name(name))
                .map(|status| (name.clone(), status))
        })
        .collect()
}
