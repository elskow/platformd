use crate::runtime::workloads::{Lifecycle, WorkloadState};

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

pub fn for_workload(workload: &WorkloadState) -> Guidance {
    match workload.lifecycle {
        Lifecycle::Unconfigured => Guidance {
            remedy: Some("Add its secrets, then retry.".into()),
            detail: Some("No traffic until the secrets file exists."),
        },
        Lifecycle::Failed => Guidance {
            remedy: Some("Read the logs, then retry.".into()),
            detail: Some("The container keeps crashing."),
        },
        Lifecycle::Waking => Guidance {
            remedy: None,
            detail: Some("Cold start in progress."),
        },
        Lifecycle::Frozen => Guidance {
            remedy: None,
            detail: Some("Idle in memory; the next request thaws it instantly."),
        },
        Lifecycle::Asleep => Guidance {
            remedy: None,
            detail: Some(match workload.kind {
                platform_domain::Kind::Service => "Sleeping until a linked app starts.",
                _ => "Sleeping until the next request.",
            }),
        },
        Lifecycle::Stopped => Guidance {
            remedy: Some("Start the deployment to resume traffic.".into()),
            detail: Some("Stopped by an operator."),
        },
        Lifecycle::Running => Guidance::default(),
    }
}
