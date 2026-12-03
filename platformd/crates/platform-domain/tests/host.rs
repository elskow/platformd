use platform_domain::{Host, Name, MAX_LABEL_LEN};

#[test]
fn accepts_ordinary_hosts() {
    assert!(Host::new("go-hello.stupid.helmyl.com").is_ok());
    assert!(Host::new("a.b").is_ok());
    assert!(Host::new("localhost").is_ok());
}

#[test]
fn normalises_case_and_trailing_dot() {
    assert_eq!(
        Host::new("Go-Hello.Example.COM.").unwrap().as_str(),
        "go-hello.example.com"
    );
}

#[test]
fn rejects_hostile_input() {
    for raw in [
        "",
        "a..b",
        "-lead.example",
        "trail-.example",
        "has space.example",
        "semi;colon.example",
        "newline\nexample",
        "slash/example",
    ] {
        assert!(Host::new(raw).is_err(), "{raw:?} should be rejected");
    }
}

#[test]
fn rejects_overlong_parts() {
    let label = "a".repeat(MAX_LABEL_LEN + 1);
    assert!(Host::new(format!("{label}.example")).is_err());
    let many = std::iter::repeat_n("abcd", 70)
        .collect::<Vec<_>>()
        .join(".");
    assert!(Host::new(many).is_err());
}

#[test]
fn builds_from_name_and_suffix() {
    let name = Name::new("go-hello").unwrap();
    assert_eq!(
        Host::with_suffix(&name, "stupid.helmyl.com")
            .unwrap()
            .as_str(),
        "go-hello.stupid.helmyl.com"
    );
    assert_eq!(
        Host::with_suffix(&name, ".stupid.helmyl.com.")
            .unwrap()
            .as_str(),
        "go-hello.stupid.helmyl.com"
    );
    assert_eq!(Host::with_suffix(&name, "").unwrap().as_str(), "go-hello");
}
