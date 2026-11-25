use crate::image::Image;
use crate::name::Name;
use crate::port::Port;
use crate::profile::Profile;
use crate::quantity::{Duration, Mem};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const DEFAULT_MEM_MIB: u32 = 64;
pub const DEFAULT_CPU: f32 = 0.25;
pub const DEFAULT_IDLE_SECS: u64 = 600;
pub const DEFAULT_COLD_START_SECS: u64 = 15;
pub const DEFAULT_HEALTH_PATH: &str = "/healthz";

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: Name,
    pub profile: Profile,
    pub image: Image,
    pub port: Port,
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
    pub env_file: Option<String>,
    #[serde(default)]
    pub volumes: Vec<Volume>,
    #[serde(default)]
    pub backup: Option<Backup>,
}

impl App {
    pub fn env_file_name(&self) -> String {
        format!("{}.env", self.name)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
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
