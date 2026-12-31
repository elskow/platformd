use platform_domain::{
    default_health, App, Duration, Image, Kind, Mem, Name, ProjectSource, DEFAULT_CPU,
    DEFAULT_MEM_MIB,
};
use std::collections::BTreeMap;

use super::contract::{ContractApp, ProjectContract};
use super::error::ContractError;

const DEFAULT_IDLE_SECS: u64 = 600;
const DEFAULT_COLD_START_SECS: u64 = 15;
const DEFAULT_HEALTH_PATH: &str = "/healthz";

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewApp {
    pub name: Name,
    pub component: String,
    pub kind: Kind,
    pub port: Option<u16>,
    pub image: Option<String>,
    pub mem: Mem,
    pub cpu: f32,
}

struct PlannedApp {
    full: String,
    name: Name,
    kind: Kind,
    port: Option<u16>,
    links: Vec<Name>,
    link_aliases: BTreeMap<Name, String>,
    required_env: Vec<String>,
    mem: Mem,
    cpu: f32,
    idle_timeout: Duration,
    cold_start_budget: Duration,
    always_on: bool,
    backup: Option<platform_domain::Backup>,
}

pub fn convert(
    project: &ProjectSource,
    contract: &ProjectContract,
) -> Result<Vec<App>, ContractError> {
    let mut apps = Vec::with_capacity(contract.apps.len());
    for (component, declared) in &contract.apps {
        apps.push(convert_one(project, contract, component, declared)?);
    }
    Ok(apps)
}

pub fn preview(
    project: &ProjectSource,
    contract: &ProjectContract,
) -> Result<Vec<PreviewApp>, ContractError> {
    let mut apps = Vec::with_capacity(contract.apps.len());
    for (component, declared) in &contract.apps {
        let planned = plan_one(project, contract, component, declared)?;
        let image = match declared.image.as_deref() {
            Some(raw) => Some(
                Image::new(raw)
                    .map_err(|error| ContractError::BadImage {
                        component: component.clone(),
                        message: error.to_string(),
                    })?
                    .as_str()
                    .to_string(),
            ),
            None => None,
        };
        apps.push(PreviewApp {
            name: planned.name,
            component: component.clone(),
            kind: planned.kind,
            port: planned.port,
            image,
            mem: planned.mem,
            cpu: planned.cpu,
        });
    }
    Ok(apps)
}

fn plan_one(
    project: &ProjectSource,
    contract: &ProjectContract,
    component: &str,
    declared: &ContractApp,
) -> Result<PlannedApp, ContractError> {
    let full = format!("{}-{component}", project.name);
    let name = Name::new(full.clone()).map_err(|source| ContractError::BadName {
        component: full.clone(),
        source,
    })?;
    let mut links = Vec::with_capacity(declared.links.len());
    let mut link_aliases = BTreeMap::new();
    let mut link_env = Vec::with_capacity(declared.links.len() * 2);
    for link in &declared.links {
        if link == component || !contract.apps.contains_key(link) {
            return Err(ContractError::BadLink {
                component: component.to_string(),
                link: link.clone(),
            });
        }
        let target = format!("{}-{link}", project.name);
        let key = link.replace('-', "_").to_ascii_uppercase();
        link_env.push(format!("{key}_HOST"));
        link_env.push(format!("{key}_PORT"));
        let target_name = Name::new(target.clone()).map_err(|source| ContractError::BadName {
            component: target,
            source,
        })?;
        link_aliases.insert(target_name.clone(), link.clone());
        links.push(target_name);
    }
    let required_env = declared
        .env
        .iter()
        .map(|variable| {
            if !valid_env_name(variable) {
                return Err(ContractError::BadEnvName {
                    component: component.to_string(),
                    name: variable.clone(),
                });
            }
            if variable == "PORT" || variable == "SERVICE_URL" || link_env.contains(variable) {
                return Err(ContractError::ReservedEnvName {
                    component: component.to_string(),
                    name: variable.clone(),
                });
            }
            Ok(variable.clone())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let kind = declared.kind;
    if declared.port == Some(0) {
        return Err(ContractError::BadPort {
            component: component.to_string(),
            port: 0,
        });
    }
    if kind == Kind::Job && declared.port.is_some() {
        return Err(ContractError::JobPort {
            component: component.to_string(),
        });
    }
    if kind == Kind::Service
        && declared.health == Some(platform_domain::Health::Tcp)
        && declared.port.is_none()
    {
        return Err(ContractError::MissingPort {
            component: component.to_string(),
        });
    }
    let overrides = project.components.get(component);
    let mem = overrides
        .and_then(|o| o.mem)
        .unwrap_or_else(|| Mem::mib(DEFAULT_MEM_MIB));
    let cpu = overrides.and_then(|o| o.cpu).unwrap_or(DEFAULT_CPU);
    let idle_timeout = overrides
        .and_then(|o| o.idle_timeout)
        .unwrap_or_else(|| Duration::secs(DEFAULT_IDLE_SECS));
    let cold_start_budget = overrides
        .and_then(|o| o.cold_start_budget)
        .unwrap_or_else(|| Duration::secs(DEFAULT_COLD_START_SECS));
    let always_on = overrides
        .and_then(|o| o.always_on)
        .unwrap_or(declared.always_on);
    let backup = overrides.and_then(|o| o.backup.clone());
    Ok(PlannedApp {
        full,
        name,
        kind,
        port: declared.port,
        links,
        link_aliases,
        required_env,
        mem,
        cpu,
        idle_timeout,
        cold_start_budget,
        always_on,
        backup,
    })
}

fn convert_one(
    project: &ProjectSource,
    contract: &ProjectContract,
    component: &str,
    declared: &ContractApp,
) -> Result<App, ContractError> {
    let planned = plan_one(project, contract, component, declared)?;
    let raw_image = declared
        .image
        .as_deref()
        .ok_or_else(|| ContractError::MissingImage {
            component: component.to_string(),
        })?;
    let image = Image::new(raw_image).map_err(|error| ContractError::BadImage {
        component: component.to_string(),
        message: error.to_string(),
    })?;
    Ok(App {
        name: planned.name,
        kind: planned.kind,
        image,
        port: planned.port,
        command: Vec::new(),
        deployment: Some(project.name.clone()),
        links: planned.links,
        link_aliases: planned.link_aliases,
        health: declared
            .health
            .unwrap_or_else(|| default_health(planned.kind, planned.port)),
        mem: planned.mem,
        cpu: planned.cpu,
        idle_timeout: planned.idle_timeout,
        cold_start_budget: planned.cold_start_budget,
        always_on: planned.always_on,
        health_path: declared
            .health_path
            .clone()
            .unwrap_or_else(|| DEFAULT_HEALTH_PATH.to_string()),
        env: BTreeMap::new(),
        required_env: planned.required_env,
        env_file: declared.secrets.then(|| format!("{}.env", planned.full)),
        volumes: declared.volumes.clone(),
        backup: planned.backup,
    })
}

fn valid_env_name(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    let Some(first) = bytes.first() else {
        return false;
    };
    first.is_ascii_uppercase()
        && bytes.len() <= 64
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_')
}
