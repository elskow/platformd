use platform_domain::{Health, Kind, Volume};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::error::ContractError;

const MAX_COMPONENTS: usize = 24;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProjectContract {
    pub version: u32,
    pub apps: BTreeMap<String, ContractApp>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BuildSpec {
    pub output: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if passes fields by reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContractApp {
    #[serde(default)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<Health>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub always_on: bool,
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub secrets: bool,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub volumes: Vec<Volume>,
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
        for (component, app) in &self.apps {
            if !valid_component(component) {
                return Err(ContractError::BadComponent {
                    component: component.clone(),
                });
            }
            if app.port == Some(0) {
                return Err(ContractError::BadPort {
                    component: component.clone(),
                    port: 0,
                });
            }
            if app.kind == Kind::Job && app.port.is_some() {
                return Err(ContractError::JobPort {
                    component: component.clone(),
                });
            }
            if app.kind == Kind::Service && app.health == Some(Health::Tcp) && app.port.is_none() {
                return Err(ContractError::MissingPort {
                    component: component.clone(),
                });
            }
            match (&app.image, &app.build) {
                (None, None) => {
                    return Err(ContractError::MissingSource {
                        component: component.clone(),
                    });
                }
                (Some(_), Some(_)) => {
                    return Err(ContractError::TwoSources {
                        component: component.clone(),
                    });
                }
                (None, Some(build)) => {
                    if !valid_build_output(&build.output) {
                        return Err(ContractError::BadBuildOutput {
                            component: component.clone(),
                            output: build.output.clone(),
                        });
                    }
                }
                (Some(_), None) => {}
            }
        }
        Ok(())
    }

    pub fn has_builds(&self) -> bool {
        self.apps.values().any(|app| app.build.is_some())
    }

    pub fn build_outputs(&self) -> Vec<(&str, &str)> {
        self.apps
            .iter()
            .filter_map(|(component, app)| {
                app.build
                    .as_ref()
                    .map(|build| (component.as_str(), build.output.as_str()))
            })
            .collect()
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

pub(super) fn valid_build_output(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 200 {
        return false;
    }
    let segments: Vec<&str> = raw.split('.').collect();
    if !(1..=16).contains(&segments.len()) {
        return false;
    }
    segments.into_iter().all(|segment| {
        if segment == "{system}" {
            return true;
        }
        let bytes = segment.as_bytes();
        let Some(first) = bytes.first() else {
            return false;
        };
        (1..=63).contains(&bytes.len())
            && (first.is_ascii_alphanumeric() || *first == b'_')
            && bytes[1..]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || *byte == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_keys_follow_the_contract_pattern() {
        assert!(valid_component("web"));
        assert!(valid_component("api-2"));
        assert!(!valid_component(""));
        assert!(!valid_component("Web"));
        assert!(!valid_component("web-"));
    }

    #[test]
    fn build_output_paths_accept_attrpaths_and_system_placeholder() {
        assert!(valid_build_output("packages.x86_64-linux.image"));
        assert!(valid_build_output("packages.{system}.image"));
        assert!(!valid_build_output(""));
        assert!(!valid_build_output("packages.{foo}.image"));
        assert!(!valid_build_output("packages..image"));
        assert!(!valid_build_output("packages.-bad.image"));
    }
}
