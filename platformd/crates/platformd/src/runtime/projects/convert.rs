use platform_domain::{
    App, DeclaredPort, Duration, Health, Image, Kind, Mem, Name, ProjectSource, DEFAULT_CPU,
};
use std::collections::BTreeMap;

use super::contract::{ContractApp, ProjectContract};
use super::error::ContractError;
use super::ports::PortAllocator;

const DEFAULT_MEM_MIB: u32 = 64;
const DEFAULT_IDLE_SECS: u64 = 600;
const DEFAULT_COLD_START_SECS: u64 = 15;
const DEFAULT_HEALTH_PATH: &str = "/healthz";

pub fn convert(
    project: &ProjectSource,
    contract: &ProjectContract,
    ports: &mut PortAllocator<'_>,
) -> Result<Vec<App>, ContractError> {
    let mut apps = Vec::with_capacity(contract.apps.len());
    for (component, declared) in &contract.apps {
        apps.push(convert_one(project, contract, component, declared, ports)?);
    }
    Ok(apps)
}

fn convert_one(
    project: &ProjectSource,
    contract: &ProjectContract,
    component: &str,
    declared: &ContractApp,
    ports: &mut PortAllocator<'_>,
) -> Result<App, ContractError> {
    let full = format!("{}-{component}", project.name);
    let name = Name::new(full.clone()).map_err(|source| ContractError::BadName {
        component: full.clone(),
        source,
    })?;
    let image = Image::new(declared.image.clone()).map_err(|error| ContractError::BadImage {
        component: component.to_string(),
        message: error.to_string(),
    })?;
    let mut links = Vec::with_capacity(declared.links.len());
    let mut link_env = Vec::with_capacity(declared.links.len());
    for link in &declared.links {
        if link == component || !contract.apps.contains_key(link) {
            return Err(ContractError::BadLink {
                component: component.to_string(),
                link: link.clone(),
            });
        }
        let target = format!("{}-{link}", project.name);
        link_env.push(format!(
            "{}_HOST",
            target.replace('-', "_").to_ascii_uppercase()
        ));
        links.push(
            Name::new(target.clone()).map_err(|source| ContractError::BadName {
                component: target,
                source,
            })?,
        );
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
    let port = match kind {
        Kind::Web => {
            let allocated = ports.allocate(&name, declared.port)?;
            DeclaredPort::new(allocated)
                .map_err(|_| ContractError::OutsidePool { port: allocated })?
        }
        Kind::Service | Kind::Job => {
            let requested = declared.port.ok_or_else(|| ContractError::MissingPort {
                component: component.to_string(),
            })?;
            DeclaredPort::new(requested).map_err(|_| ContractError::MissingPort {
                component: component.to_string(),
            })?
        }
    };
    Ok(App {
        name,
        kind,
        profile: declared.profile,
        image,
        port,
        target_port: None,
        command: Vec::new(),
        deployment: Some(project.name.clone()),
        links,
        health: declared.health.unwrap_or_else(|| default_health(kind)),
        mem: declared.mem.unwrap_or_else(|| Mem::mib(DEFAULT_MEM_MIB)),
        cpu: declared.cpu.unwrap_or(DEFAULT_CPU),
        idle_timeout: declared
            .idle_timeout
            .unwrap_or_else(|| Duration::secs(DEFAULT_IDLE_SECS)),
        cold_start_budget: declared
            .cold_start_budget
            .unwrap_or_else(|| Duration::secs(DEFAULT_COLD_START_SECS)),
        health_path: declared
            .health_path
            .clone()
            .unwrap_or_else(|| DEFAULT_HEALTH_PATH.to_string()),
        env: BTreeMap::new(),
        required_env,
        env_file: declared.secrets.then(|| format!("{full}.env")),
        volumes: declared.volumes.clone(),
        backup: declared.backup.clone(),
    })
}

fn default_health(kind: Kind) -> Health {
    match kind {
        Kind::Web => Health::Http,
        Kind::Service => Health::Tcp,
        Kind::Job => Health::None,
    }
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
