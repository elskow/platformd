use crate::image::Image;
use crate::kind::{Health, Kind};
use crate::name::Name;
use crate::quantity::{Duration, Mem};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_WEB_PORT: u16 = 8080;
pub const DEFAULT_MEM_MIB: u32 = 128;
pub const MIN_MEM_MIB: u32 = 32;
pub const DEFAULT_CPU: f32 = 0.25;
const DEFAULT_IDLE_SECS: u64 = 600;
const DEFAULT_COLD_START_SECS: u64 = 15;
const DEFAULT_HEALTH_PATH: &str = "/healthz";

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub name: Name,
    pub kind: Kind,
    pub image: Image,
    pub port: Option<u16>,
    pub command: Vec<String>,
    pub deployment: Option<Name>,
    pub links: Vec<Name>,
    pub link_aliases: BTreeMap<Name, String>,
    pub health: Health,
    pub mem: Mem,
    pub cpu: f32,
    pub idle_timeout: Duration,
    pub cold_start_budget: Duration,
    pub always_on: bool,
    pub health_path: String,
    pub env: BTreeMap<String, String>,
    pub required_env: Vec<String>,
    pub env_file: Option<String>,
    pub volumes: Vec<Volume>,
    pub backup: Option<Backup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawApp {
    name: Name,
    #[serde(default)]
    kind: Kind,
    image: Image,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    command: Vec<String>,
    #[serde(default)]
    deployment: Option<Name>,
    #[serde(default)]
    links: Vec<Name>,
    #[serde(default)]
    link_aliases: BTreeMap<Name, String>,
    #[serde(default)]
    health: Option<Health>,
    #[serde(default = "default_mem")]
    mem: Mem,
    #[serde(default = "default_cpu")]
    cpu: f32,
    #[serde(default = "default_idle_timeout")]
    idle_timeout: Duration,
    #[serde(default = "default_cold_start_budget")]
    cold_start_budget: Duration,
    #[serde(default)]
    always_on: bool,
    #[serde(default = "default_health_path")]
    health_path: String,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    required_env: Vec<String>,
    #[serde(default)]
    env_file: Option<String>,
    #[serde(default)]
    volumes: Vec<Volume>,
    #[serde(default)]
    backup: Option<Backup>,
}

impl<'de> Deserialize<'de> for App {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawApp::deserialize(deserializer)?;
        let health = raw
            .health
            .unwrap_or_else(|| default_health(raw.kind, raw.port));
        Ok(App {
            name: raw.name,
            kind: raw.kind,
            image: raw.image,
            port: raw.port,
            command: raw.command,
            deployment: raw.deployment,
            links: raw.links,
            link_aliases: raw.link_aliases,
            health,
            mem: raw.mem,
            cpu: raw.cpu,
            idle_timeout: raw.idle_timeout,
            cold_start_budget: raw.cold_start_budget,
            always_on: raw.always_on,
            health_path: raw.health_path,
            env: raw.env,
            required_env: raw.required_env,
            env_file: raw.env_file,
            volumes: raw.volumes,
            backup: raw.backup,
        })
    }
}

pub fn default_health(kind: Kind, port: Option<u16>) -> Health {
    match kind {
        Kind::Web => Health::Http,
        Kind::Service => {
            if port.is_some() {
                Health::Tcp
            } else {
                Health::None
            }
        }
        Kind::Job => Health::None,
    }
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

    pub fn auto_sleeps(&self) -> bool {
        self.kind.auto_sleeps() && !self.always_on
    }

    pub fn container_port(&self) -> Option<u16> {
        match self.kind {
            Kind::Web => Some(self.port.unwrap_or(DEFAULT_WEB_PORT)),
            Kind::Service => self.port,
            Kind::Job => None,
        }
    }

    pub fn link_env_key(&self, target: &Name) -> String {
        let base = self
            .link_aliases
            .get(target)
            .map_or(target.as_str(), String::as_str);
        base.replace('-', "_").to_ascii_uppercase()
    }

    pub fn link_env(&self) -> BTreeMap<String, String> {
        self.links
            .iter()
            .map(|target| (self.link_env_key(target), target.to_string()))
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
            if needs_quote {
                let escaped = arg.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
