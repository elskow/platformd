use crate::declared_port::DeclaredPort;
use crate::image::Image;
use crate::kind::{Health, Kind};
use crate::name::Name;
use crate::profile::Profile;
use crate::quantity::{Duration, Mem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const DEFAULT_MEM_MIB: u32 = 64;
pub const DEFAULT_CPU: f32 = 0.25;
const DEFAULT_IDLE_SECS: u64 = 600;
const DEFAULT_COLD_START_SECS: u64 = 15;
const DEFAULT_HEALTH_PATH: &str = "/healthz";

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: Name,
    #[serde(default)]
    pub kind: Kind,
    pub profile: Profile,
    pub image: Image,
    pub port: DeclaredPort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    #[serde(default)]
    pub deployment: Option<Name>,
    #[serde(default)]
    pub links: Vec<Name>,
    #[serde(default)]
    pub health: Health,
    #[serde(default = "default_mem")]
    pub mem: Mem,
    #[serde(default = "default_cpu")]
    pub cpu: f32,
    #[serde(default = "default_idle_timeout")]
    pub idle_timeout: Duration,
    #[serde(default = "default_cold_start_budget")]
    pub cold_start_budget: Duration,
    #[serde(default = "default_health_path")]
    pub health_path: String,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub required_env: Vec<String>,
    #[serde(default)]
    pub env_file: Option<String>,
    #[serde(default)]
    pub volumes: Vec<Volume>,
    #[serde(default)]
    pub backup: Option<Backup>,
}

impl App {
    pub fn deployment_name(&self) -> Option<&str> {
        self.deployment.as_ref().map(Name::as_str)
    }

    pub fn needs_env_file(&self) -> bool {
        self.env_file.is_some()
    }

    pub fn env_file_name(&self) -> String {
        format!("{}.env", self.name)
    }

    pub fn exposes_route(&self) -> bool {
        self.kind.serves_traffic()
    }

    pub fn routed_port(&self) -> Option<crate::port::Port> {
        self.exposes_route().then(|| self.port.managed()).flatten()
    }

    pub fn link_env(&self) -> BTreeMap<String, String> {
        self.links
            .iter()
            .map(|target| {
                let key = target.as_str().replace('-', "_").to_ascii_uppercase();
                (key, target.to_string())
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalBlocker {
    LastWorkload,
    LinkedBy(Vec<Name>),
}

pub fn removal_blocker(apps: &[App], target: &Name) -> Result<(), RemovalBlocker> {
    if apps.len() == 1 && &apps[0].name == target {
        return Err(RemovalBlocker::LastWorkload);
    }
    let dependents = apps
        .iter()
        .filter(|app| app.links.iter().any(|link| link == target))
        .map(|app| app.name.clone())
        .collect::<Vec<_>>();
    if dependents.is_empty() {
        Ok(())
    } else {
        Err(RemovalBlocker::LinkedBy(dependents))
    }
}

pub fn retains_port(existing: &App, requested: &DeclaredPort) -> bool {
    existing.port.get() == requested.get()
}

pub fn assign_deployment(apps: &mut [App], names: &[Name], target: &Name) {
    for app in apps {
        if names.contains(&app.name) {
            app.deployment = Some(target.clone());
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub hour: u8,
    pub keep: u32,
}

fn default_mem() -> Mem {
    Mem::mib(DEFAULT_MEM_MIB)
}

fn default_cpu() -> f32 {
    DEFAULT_CPU
}

fn default_idle_timeout() -> Duration {
    Duration::secs(DEFAULT_IDLE_SECS)
}

fn default_cold_start_budget() -> Duration {
    Duration::secs(DEFAULT_COLD_START_SECS)
}

fn default_health_path() -> String {
    DEFAULT_HEALTH_PATH.into()
}

pub fn split_command(raw: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut token_started = false;

    for ch in raw.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            token_started = true;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }
        if in_double {
            match ch {
                '"' => in_double = false,
                '\\' => escaped = true,
                _ => current.push(ch),
            }
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                token_started = true;
            }
            '\'' => {
                in_single = true;
                token_started = true;
            }
            '"' => {
                in_double = true;
                token_started = true;
            }
            c if c.is_whitespace() => {
                if token_started {
                    args.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }
    if escaped {
        return Err("command ends with a dangling backslash".to_string());
    }
    if in_single || in_double {
        return Err("command has an unclosed quote".to_string());
    }
    if token_started {
        args.push(current);
    }
    Ok(args)
}

pub fn join_command(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            let needs_quote = arg.is_empty()
                || arg
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\'));
            if !needs_quote {
                arg.clone()
            } else {
                let escaped = arg.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
