use crate::handler::form::FormErrors;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    Invalid(FormErrors),
    AlreadyExists(String),
    NotDeclared(String),
    LastWorkloadStopped,
    LinkedBy {
        name: String,
        dependents: Vec<String>,
    },
    RenameUnsupported {
        from: String,
        to: String,
    },
    PortUnsupported,
    ManagedByProject {
        name: String,
        project: String,
    },
    Repo(String),
    Apply(String),
    Audit(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Invalid(errors) => write!(f, "{errors}"),

            EditError::AlreadyExists(name) => write!(f, "{name} already exists; edit it instead"),

            EditError::NotDeclared(name) => write!(f, "{name} doesn't exist on this node"),

            EditError::LastWorkloadStopped => {
                write!(f, "refusing to remove the last app")
            }

            EditError::LinkedBy { name, dependents } => {
                let verb = if dependents.len() == 1 {
                    "links"
                } else {
                    "link"
                };
                write!(
                    f,
                    "cannot remove {name}: {} still {verb} to it",
                    if dependents.len() == 1 {
                        dependents[0].clone()
                    } else {
                        dependents.join(", ")
                    }
                )
            }

            EditError::RenameUnsupported { from, to } => write!(
                f,
                "renaming {from} to {to} is not supported; delete and recreate instead"
            ),

            EditError::PortUnsupported => {
                write!(f, "A port cannot be changed after an app is created.")
            }

            EditError::ManagedByProject { name, project } => write!(
                f,
                "{name} is defined by project {project}. Edit its contract and sync."
            ),

            EditError::Repo(detail) => write!(f, "couldn't save the change: {detail}"),

            EditError::Apply(detail) => write!(f, "the change was saved but not applied: {detail}"),

            EditError::Audit(detail) => write!(f, "the change was saved but not audited: {detail}"),
        }
    }
}

impl From<String> for EditError {
    fn from(raw: String) -> Self {
        EditError::Invalid(FormErrors::global(raw))
    }
}

impl From<FormErrors> for EditError {
    fn from(errors: FormErrors) -> Self {
        EditError::Invalid(errors)
    }
}
