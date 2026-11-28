use crate::activation::{Activation, Call};
use platform_core::{App, DesiredState, Kind};
use std::collections::BTreeSet;

/// Activation is not drift-checked the way unit files are: a workload whose
/// unit is active while its container is down, or whose socket was left
/// unarmed, stays down across ticks with no error. Everything declared and
/// not deliberately stopped belongs up, so re-assert it each tick.
///
/// The stopped deployments are passed in as data and failures are returned, so
/// this stays independent of platformd's state file and report.
pub fn heal(
    node: &dyn Activation,
    desired: &DesiredState,
    stopped: &BTreeSet<String>,
    manage_systemd: bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    if !manage_systemd {
        return errors;
    }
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
        if let Err(e) = activation {
            errors.push(format!("{}: {e}", app.name));
        }
    }
    // A target that is down while its members run makes Stop a no-op and
    // leaves the card's own control out of sync, so re-assert it as well.
    // Sleeping members are not in the target, so this never drags a bridge
    // in without a socket fd.
    let deployed: Vec<App> = desired.deployed().cloned().collect();
    for deployment in platform_core::deployment::groups(&deployed).into_keys() {
        if stopped.contains(&deployment) {
            continue;
        }
        let unit = format!("deployment-{deployment}.target");
        if let Err(e) = node.control_deployment(&unit, "start") {
            errors.push(format!("{deployment}: {e}"));
        }
    }
    errors
}

/// Start or stop one deployment, in the only order that works.
///
/// A member carries `PartOf=deployment-NAME.target` and arming a socket stops
/// its bridge, so stopping a member while the target is up tears the whole
/// deployment down. That means Start must arm first and then start the target,
/// and Stop must stop the target first and then disarm.
pub fn control_deployment(
    node: &dyn Activation,
    name: &str,
    members: &[platform_core::Name],
    start: bool,
) -> Result<(), String> {
    let unit = format!("deployment-{name}.target");
    if start {
        for member in members {
            node.enable_socket(member)
                .map_err(|e| format!("{member}: {e}"))?;
        }
        node.control_deployment(&unit, "start")
            .map_err(|e| e.to_string())
    } else {
        node.control_deployment(&unit, "stop")
            .map_err(|e| e.to_string())?;
        for member in members {
            node.disable_socket(member)
                .map_err(|e| format!("{member}: {e}"))?;
        }
        Ok(())
    }
}

/// The deployment starts by arming, so a socket-only member is ready before
/// the target pulls in its always-on siblings.
pub fn start_order(members: &[platform_core::Name]) -> Vec<Call> {
    members.iter().cloned().map(Call::EnableSocket).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activation::Recording;
    use platform_core::Name;

    fn names(raw: &[&str]) -> Vec<Name> {
        raw.iter().map(|n| Name::new(*n).expect("name")).collect()
    }

    #[test]
    fn start_arms_every_member_before_the_target() {
        let node = Recording::new();
        let members = names(&["shop-db", "shop-web"]);
        control_deployment(&node, "shop", &members, true).expect("start");
        let calls = node.calls();
        assert_eq!(
            calls,
            vec![
                Call::EnableSocket(members[0].clone()),
                Call::EnableSocket(members[1].clone()),
                Call::ControlDeployment {
                    unit: "deployment-shop.target".into(),
                    action: "start".into()
                },
            ],
            "arming after the target would tear the deployment down through PartOf="
        );
    }

    #[test]
    fn stop_stops_the_target_before_disarming() {
        let node = Recording::new();
        let members = names(&["shop-db", "shop-web"]);
        control_deployment(&node, "shop", &members, false).expect("stop");
        let calls = node.calls();
        assert_eq!(
            calls[0],
            Call::ControlDeployment {
                unit: "deployment-shop.target".into(),
                action: "stop".into()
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
        let outcome = control_deployment(&node, "shop", &members, true);
        assert!(outcome.is_err(), "a partial arm must not report success");
        assert!(
            !node.calls().iter().any(|call| matches!(
                call,
                Call::ControlDeployment { action, .. } if action == "start"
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
        let errors = heal(&node, &desired, &stopped, true);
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
        heal(&node, &desired, &empty, true);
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
    fn heal_does_nothing_when_systemd_is_unmanaged() {
        let node = Recording::new();
        let desired = platform_core::DesiredState { apps: Vec::new() };
        let empty = std::collections::BTreeSet::new();
        heal(&node, &desired, &empty, false);
        assert!(node.calls().is_empty());
    }
}
