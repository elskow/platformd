use super::state::State;
use platform_domain::{
    next_from_readiness, next_from_status, App, CheckedApp, Kind, Lifecycle, Name, Readiness,
    Transition, UnitStatus,
};

impl State {
    pub fn transitions(&self, spec: &[CheckedApp]) -> Vec<Transition> {
        let mut out = Vec::new();

        for validated in spec {
            let app = &validated.app;
            let current = self.workloads.get(app.name.as_str()).map(|w| w.lifecycle);
            let target = next_from_readiness(&validated.readiness, current, app.kind);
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

        for (name, workload) in &self.workloads {
            if spec.iter().any(|v| v.app.name.as_str() == name) {
                continue;
            }
            let Ok(valid) = Name::new(name.clone()) else {
                continue;
            };
            out.push(Transition {
                name: valid,
                from: Some(workload.lifecycle),
                to: None,
                reason: "removed from apps.yaml".into(),
            });
        }

        out
    }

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
                        last_active: if lifecycle == Lifecycle::Running {
                            now
                        } else {
                            0
                        },
                        last_bridge_cpu_usec: 0,
                    },
                );
            }
            _ => {
                self.workloads.remove(transition.name.as_str());
            }
        }
        self.generation += 1;
    }

    pub fn observe(&mut self, name: &Name, status: &UnitStatus, now: u64) -> Vec<Transition> {
        let Some(workload) = self.workloads.get(name.as_str()) else {
            return Vec::new();
        };
        let current = workload.lifecycle;
        let kind = workload.kind;
        let target = next_from_status(status, current, kind);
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
                    platform_domain::FAILURE_WINDOW_SECS
                )
            } else if kind == Kind::Web && !status.bridge_active {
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
            if target == Lifecycle::Running {
                workload.last_active = now;
            }
            self.generation += 1;
        }
        vec![transition]
    }

    pub fn mark_asleep(&mut self, name: &Name, now: u64) -> Option<Transition> {
        let workload = self.workloads.get_mut(name.as_str())?;
        if workload.lifecycle != Lifecycle::Running {
            return None;
        }
        workload.lifecycle = Lifecycle::Asleep;
        workload.since = now;
        self.generation += 1;
        Some(Transition {
            name: name.clone(),
            from: Some(Lifecycle::Running),
            to: Some(Lifecycle::Asleep),
            reason: "idle; no active dependents".into(),
        })
    }
}
