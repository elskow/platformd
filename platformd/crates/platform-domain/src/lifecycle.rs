use crate::{has_flapped, Name, Readiness, UnitStatus};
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

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the lifecycle contract passes effective auto-sleep as one explicit bool"
)]
pub fn next_from_readiness(
    readiness: &Readiness,
    current: Option<Lifecycle>,
    auto_sleeps: bool,
) -> Option<Lifecycle> {
    match readiness {
        Readiness::Ready => match current {
            Some(Lifecycle::Waking | Lifecycle::Running) => None,
            Some(Lifecycle::Asleep | Lifecycle::Frozen | Lifecycle::Stopped) if auto_sleeps => None,
            Some(Lifecycle::Asleep | Lifecycle::Frozen | Lifecycle::Stopped) => {
                Some(Lifecycle::Running)
            }
            _ if auto_sleeps => Some(Lifecycle::Asleep),
            _ => Some(Lifecycle::Running),
        },
        Readiness::MissingEnvFile { .. } => match current {
            Some(Lifecycle::Unconfigured) => None,
            _ => Some(Lifecycle::Unconfigured),
        },
    }
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the lifecycle contract passes effective auto-sleep as one explicit bool"
)]
pub fn next_from_status(
    status: &UnitStatus,
    current: Lifecycle,
    auto_sleeps: bool,
) -> Option<Lifecycle> {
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
            if status.active && !status.frozen =>
        {
            Some(Lifecycle::Running)
        }
        Lifecycle::Waking if status.activating => None,
        Lifecycle::Waking => Some(if auto_sleeps {
            Lifecycle::Asleep
        } else {
            Lifecycle::Stopped
        }),
        Lifecycle::Running | Lifecycle::Frozen if !status.active => {
            if auto_sleeps {
                Some(Lifecycle::Asleep)
            } else {
                Some(Lifecycle::Stopped)
            }
        }
        _ => None,
    }
}
