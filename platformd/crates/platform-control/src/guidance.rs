use platform_runtime::workloads::{Lifecycle, WorkloadState};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Guidance {
    pub remedy: Option<String>,
    pub detail: Option<&'static str>,
}

impl Guidance {
    pub fn remedy_text(&self) -> String {
        self.remedy.clone().unwrap_or_default()
    }

    pub fn detail_text(&self) -> String {
        self.detail.unwrap_or_default().to_string()
    }
}

pub fn for_workload(name: &str, workload: &WorkloadState) -> Guidance {
    match workload.lifecycle {
        Lifecycle::Unconfigured => {
            let reason = match &workload.missing_env_file {
                Some(detail) => detail.clone(),
                None => "the env file is missing".into(),
            };
            Guidance {
                remedy: Some(format!("{reason} — then retry {name}")),
                detail: Some("no route until the env file exists with mode 0600"),
            }
        }
        Lifecycle::Failed => Guidance {
            remedy: Some(format!("read the logs, then retry {name}")),
            detail: Some("the container has stopped restarting"),
        },
        Lifecycle::Waking => Guidance {
            remedy: None,
            detail: Some("cold start in progress"),
        },
        Lifecycle::Asleep => Guidance {
            remedy: None,
            detail: Some("sleeping until the next request"),
        },
        Lifecycle::Stopped => Guidance {
            remedy: Some("stopped by an operator — start it to resume traffic".to_string()),
            detail: Some("deliberately stopped"),
        },
        Lifecycle::Running => Guidance::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workload(lifecycle: Lifecycle, missing_env_file: Option<String>) -> WorkloadState {
        WorkloadState {
            kind: platform_core::Kind::Web,
            deployment: None,
            lifecycle,
            port: 8101,
            missing_env_file,
            since: 0,
        }
    }

    #[test]
    fn unconfigured_names_the_env_file_and_the_next_step() {
        let guidance = for_workload(
            "go-hello",
            &workload(
                Lifecycle::Unconfigured,
                Some("/home/apps/.config/apps/go-hello.env (missing)".into()),
            ),
        );
        let remedy = guidance.remedy_text();
        assert!(remedy.contains("/home/apps/.config/apps/go-hello.env"));
        assert!(remedy.ends_with("then retry go-hello"));
    }

    #[test]
    fn failed_points_at_the_logs() {
        let guidance = for_workload("go-hello", &workload(Lifecycle::Failed, None));
        assert!(guidance.remedy_text().contains("retry go-hello"));
        assert!(guidance.detail_text().contains("restart"));
    }

    #[test]
    fn a_healthy_workload_needs_no_action() {
        let guidance = for_workload("go-hello", &workload(Lifecycle::Running, None));
        assert_eq!(guidance, Guidance::default());
    }

    #[test]
    fn sleeping_and_waking_explain_themselves_without_an_action() {
        for lifecycle in [Lifecycle::Asleep, Lifecycle::Waking] {
            let guidance = for_workload("go-hello", &workload(lifecycle, None));
            assert!(guidance.remedy.is_none(), "{lifecycle:?} needs no action");
            assert!(!guidance.detail_text().is_empty(), "{lifecycle:?} explains");
        }
    }
}
