use crate::{has_flapped, Kind, Name, Readiness, UnitStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    Unconfigured,
    Stopped,
    Asleep,
    Frozen,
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
            Lifecycle::Frozen => "frozen",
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
            Some(
                Lifecycle::Waking
                | Lifecycle::Running
                | Lifecycle::Frozen
                | Lifecycle::Asleep
                | Lifecycle::Stopped,
            ),
        )
        | (Readiness::MissingEnvFile { .. }, Some(Lifecycle::Unconfigured)) => None,
        (Readiness::Ready, _) if !kind.auto_sleeps() => Some(Lifecycle::Running),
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
    if status.frozen {
        return match current {
            Lifecycle::Frozen => None,
            _ => Some(Lifecycle::Frozen),
        };
    }
    match current {
        Lifecycle::Asleep | Lifecycle::Stopped | Lifecycle::Frozen | Lifecycle::Running
            if status.activating && !status.active =>
        {
            Some(Lifecycle::Waking)
        }
        Lifecycle::Asleep
        | Lifecycle::Waking
        | Lifecycle::Stopped
        | Lifecycle::Frozen
        | Lifecycle::Failed
            if status.serving(kind) =>
        {
            Some(Lifecycle::Running)
        }
        Lifecycle::Waking if status.activating => None,
        Lifecycle::Waking => Some(Lifecycle::Asleep),
        Lifecycle::Running | Lifecycle::Frozen if !status.active => {
            if kind.auto_sleeps() {
                Some(Lifecycle::Asleep)
            } else {
                Some(Lifecycle::Stopped)
            }
        }
        _ => None,
    }
}
