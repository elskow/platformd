use crate::form::FormErrors;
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
                write!(f, "refusing to remove the last component")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_variant_reads_as_a_sentence() {
        let cases = [
            EditError::AlreadyExists("go-hello".into()),
            EditError::NotDeclared("go-hello".into()),
            EditError::LastWorkloadStopped,
            EditError::RenameUnsupported {
                from: "a".into(),
                to: "b".into(),
            },
            EditError::Repo("push rejected".into()),
            EditError::Apply("nginx reload failed".into()),
        ];
        for case in cases {
            let text = case.to_string();
            assert!(!text.is_empty());
            assert!(
                !text.ends_with('.'),
                "{text} will be rendered inside a sentence"
            );
        }
    }

    #[test]
    fn a_linked_target_cannot_be_removed() {
        let error = EditError::LinkedBy {
            name: "db-1".into(),
            dependents: vec!["web-app".into()],
        };
        let text = error.to_string();
        assert!(text.contains("db-1"), "{text}");
        assert!(
            text.contains("web-app"),
            "the message must name who blocks it"
        );
    }

    #[test]
    fn several_dependents_are_all_named() {
        let error = EditError::LinkedBy {
            name: "db-1".into(),
            dependents: vec!["a-app".into(), "b-app".into()],
        };
        assert!(error.to_string().contains("a-app, b-app"));
    }

    #[test]
    fn repo_and_apply_are_distinguishable() {
        let repo = EditError::Repo("x".into()).to_string();
        let apply = EditError::Apply("x".into()).to_string();
        assert_ne!(repo, apply, "the UI must be able to tell them apart");
    }
}
