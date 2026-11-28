use super::state::State;
use platform_core::{has_flapped, App, CheckedApp, Name, Port, Readiness, UnitStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    Unconfigured,
    Stopped,
    Asleep,
    Waking,
    Running,
    Failed,
}

impl Lifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            Lifecycle::Unconfigured => "unconfigured",
            Lifecycle::Stopped => "stopped",
            Lifecycle::Asleep => "asleep",
            Lifecycle::Waking => "waking",
            Lifecycle::Running => "running",
            Lifecycle::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub name: Name,
    pub from: Option<Lifecycle>,
    pub to: Option<Lifecycle>,
    pub reason: String,
}

impl State {
    /// Transitions the spec alone demands: new workloads appear, removed ones
    /// retire, readiness moves. Deliberate states (`Stopped`, `Asleep`,
    /// `Waking`, `Running`) are left for `observe` and `heal` to manage, so a
    /// reconcile can never restart something the operator stopped.
    pub fn transitions(&self, spec: &[CheckedApp]) -> Vec<Transition> {
        let mut out = Vec::new();

        for validated in spec {
            let app = &validated.app;
            let current = self.workloads.get(app.name.as_str()).map(|w| w.lifecycle);
            let target = match (&validated.readiness, current) {
                (Readiness::Ready, Some(Lifecycle::Waking | Lifecycle::Running)) => None,
                (Readiness::Ready, Some(Lifecycle::Asleep)) => None,
                (Readiness::Ready, Some(Lifecycle::Stopped)) => None,
                (Readiness::Ready, _) if !app.kind.sleeps() => Some(Lifecycle::Running),
                (Readiness::Ready, _) => Some(Lifecycle::Asleep),
                (Readiness::MissingEnvFile { .. }, Some(Lifecycle::Unconfigured)) => None,
                (Readiness::MissingEnvFile { .. }, _) => Some(Lifecycle::Unconfigured),
            };
            if let Some(to) = target {
                out.push(Transition {
                    name: app.name.clone(),
                    from: current,
                    to: Some(to),
                    reason: match &validated.readiness {
                        Readiness::Ready => "readiness satisfied".into(),
                        Readiness::MissingEnvFile { reason, .. } => {
                            format!("readiness lost: {reason}")
                        }
                    },
                });
            }
        }

        for name in self.workloads.keys() {
            if !spec.iter().any(|v| v.app.name.as_str() == name) {
                let from = self.workloads[name].lifecycle;
                out.push(Transition {
                    name: Name::new(name.clone()).expect("state names were validated on write"),
                    from: Some(from),
                    to: None,
                    reason: "removed from apps.yaml".into(),
                });
            }
        }

        out
    }

    /// Fields that follow the spec without a transition: kind, deployment and
    /// port move freely because no unit decision depends on the old value.
    pub fn sync_metadata(&mut self, spec: &[CheckedApp]) {
        for checked in spec {
            let app = &checked.app;
            let Some(workload) = self.workloads.get_mut(app.name.as_str()) else {
                continue;
            };
            let kind_changed = workload.kind != app.kind;
            let deployment_changed = workload.deployment.as_deref() != app.deployment_name();
            let port_changed = workload.port != app.port.get();
            if kind_changed || deployment_changed || port_changed {
                workload.kind = app.kind;
                workload.deployment = app.deployment_name().map(str::to_string);
                workload.port = app.port.get();
                self.generation += 1;
            }
        }
    }

    pub fn apply(
        &mut self,
        transition: &Transition,
        app: Option<&App>,
        readiness: Option<&Readiness>,
        now: u64,
    ) {
        match (transition.to, app) {
            (Some(lifecycle), Some(app)) => {
                let missing_env_file = match (lifecycle, readiness) {
                    (Lifecycle::Unconfigured, Some(Readiness::MissingEnvFile { path, reason })) => {
                        Some(format!("{} ({reason})", path.display()))
                    }
                    (Lifecycle::Unconfigured, _) => Some(app.env_file_name()),
                    _ => None,
                };
                self.workloads.insert(
                    app.name.to_string(),
                    super::state::WorkloadState {
                        lifecycle,
                        port: app.port.get(),
                        kind: app.kind,
                        deployment: app.deployment_name().map(str::to_string),
                        missing_env_file,
                        since: now,
                    },
                );
            }
            _ => {
                self.workloads.remove(transition.name.as_str());
            }
        }
        self.generation += 1;
    }

    /// The node says what a workload is actually doing; the recorded lifecycle
    /// follows. A flapping unit latches to `Failed` and stays there until it
    /// serves again — it is the only transition that can leave `Failed`.
    pub fn observe(&mut self, name: &Name, status: &UnitStatus, now: u64) -> Vec<Transition> {
        let Some(workload) = self.workloads.get(name.as_str()) else {
            return Vec::new();
        };
        let current = workload.lifecycle;
        let kind = workload.kind;
        let target = if has_flapped(status) {
            match current {
                Lifecycle::Failed => None,
                _ => Some(Lifecycle::Failed),
            }
        } else {
            match current {
                Lifecycle::Asleep if status.activating => Some(Lifecycle::Waking),
                Lifecycle::Asleep if status.serving(kind) => Some(Lifecycle::Running),
                Lifecycle::Waking if status.serving(kind) => Some(Lifecycle::Running),
                Lifecycle::Waking if status.activating => None,
                Lifecycle::Waking => Some(Lifecycle::Asleep),
                Lifecycle::Running if !status.serving(kind) && kind.sleeps() => {
                    Some(Lifecycle::Asleep)
                }
                Lifecycle::Running if !status.active => Some(Lifecycle::Stopped),
                Lifecycle::Running if !status.serving(kind) => Some(Lifecycle::Stopped),
                Lifecycle::Stopped if status.serving(kind) => Some(Lifecycle::Running),
                Lifecycle::Failed if status.serving(kind) => Some(Lifecycle::Running),
                _ => None,
            }
        };
        let Some(target) = target else {
            return Vec::new();
        };
        let transition = Transition {
            name: name.clone(),
            from: Some(current),
            to: Some(target),
            reason: if target == Lifecycle::Failed {
                format!(
                    "{} restarts in {}s",
                    status.restart_count,
                    platform_core::FAILURE_WINDOW_SECS
                )
            } else if !status.bridge_active {
                "bridge is down; nothing is serving".into()
            } else if status.activating {
                "container is starting".into()
            } else {
                format!("unit active={}", status.active)
            },
        };
        if let Some(workload) = self.workloads.get_mut(name.as_str()) {
            workload.lifecycle = target;
            workload.since = now;
            self.generation += 1;
        }
        vec![transition]
    }

    pub fn port_of(&self, name: &Name) -> Option<Port> {
        self.workloads
            .get(name.as_str())
            .and_then(|w| Port::new(w.port).ok())
    }
}
