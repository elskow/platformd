use platformd::handler::apps::EditError;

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
        assert_ne!(text, "");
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
