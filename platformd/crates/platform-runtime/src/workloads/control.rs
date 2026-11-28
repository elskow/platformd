use crate::activation::{Activation, DeploymentAction, OperationError};
use platform_core::{App, DesiredState, Kind, Name};
use std::collections::BTreeSet;

pub fn heal(
    node: &dyn Activation,
    desired: &DesiredState,
    stopped: &BTreeSet<String>,
) -> Vec<OperationError> {
    let mut errors = Vec::new();
    for app in desired.deployed() {
        if app
            .deployment_name()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let activation = if app.kind.sleeps() {
            node.ensure_socket(&app.name)
        } else if app.kind == Kind::Job {
            Ok(())
        } else {
            node.start_unit(&app.name)
        };
        if let Err(source) = activation {
            errors.push(OperationError {
                target: app.name.to_string(),
                source,
            });
        }
    }
    let deployed: Vec<App> = desired.deployed().cloned().collect();
    for deployment in platform_core::deployment::groups(&deployed).into_keys() {
        if stopped.contains(&deployment) {
            continue;
        }
        let unit = format!("deployment-{deployment}.target");
        if let Err(source) = node.control_deployment(&unit, DeploymentAction::Start) {
            errors.push(OperationError {
                target: deployment,
                source,
            });
        }
    }
    errors
}

pub fn control_deployment(
    node: &dyn Activation,
    name: &str,
    members: &[Name],
    action: DeploymentAction,
) -> Result<(), OperationError> {
    let unit = format!("deployment-{name}.target");
    let failed = |target: String| move |source| OperationError { target, source };
    match action {
        DeploymentAction::Start => {
            for member in members {
                node.enable_socket(member)
                    .map_err(failed(member.to_string()))?;
            }
            node.control_deployment(&unit, action)
                .map_err(failed(name.to_string()))
        }
        DeploymentAction::Stop => {
            node.control_deployment(&unit, action)
                .map_err(failed(name.to_string()))?;
            for member in members {
                node.disable_socket(member)
                    .map_err(failed(member.to_string()))?;
            }
            Ok(())
        }
    }
}

pub fn activate(
    node: &dyn Activation,
    installed: &[(Name, Kind, Option<String>)],
    stopped: &BTreeSet<String>,
) -> Vec<OperationError> {
    let mut errors = Vec::new();
    if installed.is_empty() {
        return errors;
    }
    if let Err(source) = node.daemon_reload() {
        errors.push(OperationError {
            target: "daemon-reload".into(),
            source,
        });
        return errors;
    }
    if let Err(source) = node.ensure_network() {
        errors.push(OperationError {
            target: "network".into(),
            source,
        });
    }
    for (name, kind, deployment) in installed {
        if deployment
            .as_deref()
            .is_some_and(|group| stopped.contains(group))
        {
            continue;
        }
        let outcome = if kind.sleeps() {
            node.enable_socket(name)
        } else {
            node.start_unit(name)
        };
        if let Err(source) = outcome {
            errors.push(OperationError {
                target: name.to_string(),
                source,
            });
        }
    }
    errors
}

#[derive(Debug)]
pub enum BridgeRefresh {
    Restarted(Name),
    Failed(OperationError),
}

pub fn refresh_bridges(node: &dyn Activation, changed: &[Name]) -> Vec<BridgeRefresh> {
    let mut out = Vec::new();
    for name in changed {
        match node.bridge_is_active(name) {
            Ok(true) => match node.restart_bridge(name) {
                Ok(()) => out.push(BridgeRefresh::Restarted(name.clone())),
                Err(source) => out.push(BridgeRefresh::Failed(OperationError {
                    target: name.to_string(),
                    source,
                })),
            },
            Ok(false) => {}
            Err(source) => out.push(BridgeRefresh::Failed(OperationError {
                target: name.to_string(),
                source,
            })),
        }
    }
    out
}

pub fn warm_up(node: &dyn Activation, app: &App) -> String {
    let budget = std::time::Duration::from_secs(app.cold_start_budget.secs_value());
    match node.probe_health(app.port.container(), &app.health_path, budget) {
        Ok(elapsed) => format!("{} ready in {}ms", app.name, elapsed.as_millis()),
        Err(e) => format!("{} did not warm up: {e}", app.name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activation::{Call, DeploymentAction, Noop, Recording};
    use platform_core::Name;

    fn names(raw: &[&str]) -> Vec<Name> {
        raw.iter().map(|n| Name::new(*n).expect("name")).collect()
    }

    #[test]
    fn start_arms_every_member_before_the_target() {
        let node = Recording::new();
        let members = names(&["shop-db", "shop-web"]);
        control_deployment(&node, "shop", &members, DeploymentAction::Start).expect("start");
        let calls = node.calls();
        assert_eq!(
            calls,
            vec![
                Call::EnableSocket(members[0].clone()),
                Call::EnableSocket(members[1].clone()),
                Call::ControlDeployment {
                    unit: "deployment-shop.target".into(),
                    action: DeploymentAction::Start
                },
            ],
            "arming after the target would tear the deployment down through PartOf="
        );
    }

    #[test]
    fn stop_stops_the_target_before_disarming() {
        let node = Recording::new();
        let members = names(&["shop-db", "shop-web"]);
        control_deployment(&node, "shop", &members, DeploymentAction::Stop).expect("stop");
        let calls = node.calls();
        assert_eq!(
            calls[0],
            Call::ControlDeployment {
                unit: "deployment-shop.target".into(),
                action: DeploymentAction::Stop
            },
            "disarming first stops a member, which stops the target anyway"
        );
        assert_eq!(calls[1], Call::DisableSocket(members[0].clone()));
        assert_eq!(calls[2], Call::DisableSocket(members[1].clone()));
    }

    #[test]
    fn a_failing_arm_stops_the_start() {
        let node = Recording::failing(Call::EnableSocket(Name::new("shop-db").expect("name")));
        let members = names(&["shop-db", "shop-web"]);
        let outcome = control_deployment(&node, "shop", &members, DeploymentAction::Start);
        let error = outcome.expect_err("a partial arm must not report success");
        assert_eq!(error.target, "shop-db");
        assert!(
            !node.calls().iter().any(|call| matches!(
                call,
                Call::ControlDeployment { action, .. } if *action == DeploymentAction::Start
            )),
            "the target must not start when a member's socket is unarmed"
        );
    }

    #[test]
    fn heal_skips_stopped_deployments_and_started_targets() {
        let node = Recording::new();
        let desired = platform_core::parse(
            "apps:\n  - name: shop-web\n    kind: web\n    profile: generic\n    image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    port: 8101\n    deployment: shop\n  - name: shop-db\n    kind: service\n    profile: generic\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 5432\n    health: tcp\n    deployment: shop\n",
        )
        .expect("spec");
        let desired = platform_core::DesiredState {
            apps: desired
                .into_iter()
                .map(|app| platform_core::CheckedApp {
                    app,
                    readiness: platform_core::Readiness::Ready,
                })
                .collect(),
        };
        let stopped = std::collections::BTreeSet::from(["shop".to_string()]);
        let errors = heal(&node, &desired, &stopped);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            node.calls(),
            Vec::new(),
            "a deliberately stopped deployment must not be healed back up"
        );
    }

    #[test]
    fn heal_reasserts_an_running_deployment() {
        let node = Recording::new();
        let desired = platform_core::parse(
            "apps:\n  - name: shop-web\n    kind: web\n    profile: generic\n    image: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    port: 8101\n    deployment: shop\n  - name: shop-db\n    kind: service\n    profile: generic\n    image: ghcr.io/x/b@sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    port: 5432\n    health: tcp\n    deployment: shop\n",
        )
        .expect("spec");
        let desired = platform_core::DesiredState {
            apps: desired
                .into_iter()
                .map(|app| platform_core::CheckedApp {
                    app,
                    readiness: platform_core::Readiness::Ready,
                })
                .collect(),
        };
        let empty = std::collections::BTreeSet::new();
        heal(&node, &desired, &empty);
        let calls = node.calls();
        assert!(
            calls.contains(&Call::EnsureSocket(Name::new("shop-web").expect("name"))),
            "the web member's socket is re-armed: {calls:?}"
        );
        assert!(
            calls.contains(&Call::Start(Name::new("shop-db").expect("name"))),
            "the always-on member is started: {calls:?}"
        );
        assert!(
            calls.iter().any(|call| matches!(
                call,
                Call::ControlDeployment { unit, .. } if unit == "deployment-shop.target"
            )),
            "the target is re-asserted: {calls:?}"
        );
    }

    #[test]
    fn heal_against_noop_is_a_noop() {
        let node = Noop;
        let desired = platform_core::DesiredState { apps: Vec::new() };
        let empty = std::collections::BTreeSet::new();
        assert!(heal(&node, &desired, &empty).is_empty());
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;
    use crate::activation::{Call, Noop, Recording};
    use platform_core::Name;

    fn installed(raw: &[(&str, Kind, Option<&str>)]) -> Vec<(Name, Kind, Option<String>)> {
        raw.iter()
            .map(|(name, kind, deployment)| {
                (
                    Name::new(*name).expect("name"),
                    *kind,
                    deployment.map(str::to_string),
                )
            })
            .collect()
    }

    #[test]
    fn activate_reloads_and_arms_new_units() {
        let node = Recording::new();
        let members = installed(&[
            ("shop-web", Kind::Web, None),
            ("shop-db", Kind::Service, None),
        ]);
        let errors = activate(&node, &members, &BTreeSet::new());
        assert!(errors.is_empty(), "{errors:?}");
        let calls = node.calls();
        assert_eq!(calls[0], Call::DaemonReload);
        assert_eq!(calls[1], Call::EnsureNetwork);
        assert!(
            calls.contains(&Call::EnableSocket(Name::new("shop-web").unwrap())),
            "a sleeping workload is armed, not started: {calls:?}"
        );
        assert!(
            calls.contains(&Call::Start(Name::new("shop-db").unwrap())),
            "an always-on workload is started: {calls:?}"
        );
    }

    #[test]
    fn activate_skips_stopped_deployments() {
        let node = Recording::new();
        let members = installed(&[("shop-web", Kind::Web, Some("shop"))]);
        let stopped = std::collections::BTreeSet::from(["shop".to_string()]);
        activate(&node, &members, &stopped);
        assert!(
            !node
                .calls()
                .iter()
                .any(|call| matches!(call, Call::EnableSocket(_) | Call::Start(_))),
            "a deliberately stopped deployment must not be re-armed"
        );
    }

    #[test]
    fn activate_against_noop_makes_no_calls() {
        let members = installed(&[("shop-web", Kind::Web, None)]);
        let errors = activate(&Noop, &members, &BTreeSet::new());
        assert!(errors.is_empty());
    }

    #[test]
    fn bridges_restart_only_when_active() {
        let node = Recording::new();
        let names = vec![Name::new("shop-web").unwrap()];
        refresh_bridges(&node, &names);
        assert!(
            !node
                .calls()
                .iter()
                .any(|call| matches!(call, Call::RestartBridge(_))),
            "an inactive bridge is left alone: {:?}",
            node.calls()
        );
    }

    #[test]
    fn warm_up_reports_the_probe_outcome() {
        let node = Recording::new();
        let app: App = serde_yaml::from_str(
            "name: shop-web\nprofile: go\nimage: ghcr.io/x/a@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nport: 8101\n",
        )
        .expect("app");
        let message = warm_up(&node, &app);
        assert!(message.contains("shop-web"), "{message}");
        assert_eq!(
            node.calls(),
            vec![Call::ProbeHealth { port: 9101 }],
            "warming up probes the published container port exactly once"
        );
    }
}
