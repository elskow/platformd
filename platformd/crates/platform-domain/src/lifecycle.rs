use crate::{has_flapped, Kind, Name, Readiness, UnitStatus};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub name: Name,
    pub from: Option<Lifecycle>,
    pub to: Option<Lifecycle>,
    pub reason: String,
}

pub fn next_from_readiness(
    readiness: &Readiness,
    current: Option<Lifecycle>,
    kind: Kind,
) -> Option<Lifecycle> {
    match (readiness, current) {
        (
            Readiness::Ready,
            Some(Lifecycle::Waking | Lifecycle::Running | Lifecycle::Asleep | Lifecycle::Stopped),
        )
        | (Readiness::MissingEnvFile { .. }, Some(Lifecycle::Unconfigured)) => None,
        (Readiness::Ready, _) if !kind.socket_activated() => Some(Lifecycle::Running),
        (Readiness::Ready, _) => Some(Lifecycle::Asleep),
        (Readiness::MissingEnvFile { .. }, _) => Some(Lifecycle::Unconfigured),
    }
}

pub fn next_from_status(status: &UnitStatus, current: Lifecycle, kind: Kind) -> Option<Lifecycle> {
    if has_flapped(status) {
        return match current {
            Lifecycle::Failed => None,
            _ => Some(Lifecycle::Failed),
        };
    }
    match current {
        Lifecycle::Asleep | Lifecycle::Stopped | Lifecycle::Running
            if status.activating && !status.serving(kind) =>
        {
            Some(Lifecycle::Waking)
        }
        Lifecycle::Asleep | Lifecycle::Waking | Lifecycle::Stopped | Lifecycle::Failed
            if status.serving(kind) =>
        {
            Some(Lifecycle::Running)
        }
        Lifecycle::Waking if status.activating => None,
        Lifecycle::Waking => Some(Lifecycle::Asleep),
        Lifecycle::Running if !status.serving(kind) && kind.socket_activated() => {
            Some(Lifecycle::Asleep)
        }
        Lifecycle::Running if !status.active || !status.serving(kind) => Some(Lifecycle::Stopped),
        _ => None,
    }
}
