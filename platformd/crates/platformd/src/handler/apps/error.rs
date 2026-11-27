use std::fmt;

/// Why an apps.yaml edit was refused, or how it failed after being accepted.
///
/// The console has to say something different for each of these: "that name is
/// taken, edit it instead" is not the same failure as "git rejected the push".
/// Carrying one `String` loses that distinction and the UI can only echo it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    Invalid(String),
    AlreadyExists(String),
    NotDeclared(String),
    LastWorkloadStopped,
    RenameUnsupported { from: String, to: String },
    Repo(String),
    Apply(String),
    Audit(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Invalid(detail) => write!(f, "{detail}"),
            EditError::AlreadyExists(name) => write!(f, "{name} already exists; edit it instead"),
            EditError::NotDeclared(name) => write!(f, "{name} is not declared"),
            EditError::LastWorkloadStopped => {
                write!(f, "refusing to remove the last workload")
            }
            EditError::RenameUnsupported { from, to } => write!(
                f,
                "renaming {from} to {to} is not supported; delete and recreate instead"
            ),
            EditError::Repo(detail) => write!(f, "the apps.yaml commit failed: {detail}"),
            EditError::Apply(detail) => write!(f, "the change was saved but not applied: {detail}"),
            EditError::Audit(detail) => write!(f, "the change was saved but not audited: {detail}"),
        }
    }
}

impl From<String> for EditError {
    fn from(raw: String) -> Self {
        EditError::Invalid(raw)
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
    fn repo_and_apply_are_distinguishable() {
        let repo = EditError::Repo("x".into()).to_string();
        let apply = EditError::Apply("x".into()).to_string();
        assert_ne!(repo, apply, "the UI must be able to tell them apart");
    }
}
