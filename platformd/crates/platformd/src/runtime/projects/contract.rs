use platform_domain::{Backup, Health, Kind, Mem, Profile, Volume};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;

use super::error::ContractError;

const MAX_COMPONENTS: usize = 24;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProjectContract {
    pub version: u32,
    pub apps: BTreeMap<String, ContractApp>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContractApp {
    #[serde(default)]
    pub kind: Kind,
    #[serde(serialize_with = "serialize_profile")]
    pub profile: Profile,
    pub image: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub health: Option<Health>,
    #[serde(default, serialize_with = "serialize_mem")]
    pub mem: Option<Mem>,
    #[serde(default)]
    pub cpu: Option<f32>,
    #[serde(default, serialize_with = "serialize_duration")]
    pub idle_timeout: Option<platform_domain::Duration>,
    #[serde(default, serialize_with = "serialize_duration")]
    pub cold_start_budget: Option<platform_domain::Duration>,
    #[serde(default)]
    pub health_path: Option<String>,
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub secrets: bool,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub volumes: Vec<Volume>,
    #[serde(default)]
    pub backup: Option<Backup>,
}

impl ProjectContract {
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.version != 1 {
            return Err(ContractError::BadVersion { got: self.version });
        }
        if !(1..=MAX_COMPONENTS).contains(&self.apps.len()) {
            return Err(ContractError::ComponentCount {
                got: self.apps.len(),
            });
        }
        for component in self.apps.keys() {
            if !valid_component(component) {
                return Err(ContractError::BadComponent {
                    component: component.clone(),
                });
            }
        }
        Ok(())
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde serializes fields through references"
)]
fn serialize_profile<S: Serializer>(profile: &Profile, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(profile.label())
}

#[expect(
    clippy::ref_option,
    clippy::trivially_copy_pass_by_ref,
    reason = "serde serializes fields through references"
)]
fn serialize_mem<S: Serializer>(value: &Option<Mem>, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
        Some(mem) => serializer.serialize_str(&mem.to_string()),
        None => serializer.serialize_none(),
    }
}

#[expect(
    clippy::ref_option,
    reason = "serde serializes fields through references"
)]
fn serialize_duration<S: Serializer>(
    value: &Option<platform_domain::Duration>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(duration) => serializer.serialize_str(&duration.to_string()),
        None => serializer.serialize_none(),
    }
}

fn valid_component(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    let Some(first) = bytes.first() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.len() <= 31
        && bytes.last() != Some(&b'-')
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::valid_component;

    #[test]
    fn component_keys_follow_the_contract_pattern() {
        assert!(valid_component("web"));
        assert!(valid_component("db-2"));
        assert!(!valid_component("Web"));
        assert!(!valid_component("web-"));
        assert!(!valid_component(""));
        assert!(!valid_component("-web"));
        assert!(!valid_component(&"a".repeat(32)));
    }
}
