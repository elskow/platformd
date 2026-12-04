use platform_domain::App;
use platformd::runtime::units::render;
use std::fmt::Write as _;

fn app(extra: &str) -> App {
    let body = extra.lines().fold(String::new(), |mut acc, line| {
        let _ = writeln!(acc, "{}", line.trim_start());
        acc
    });
    parse(&body)
}

fn parse(extra: &str) -> App {
    serde_yaml::from_str(&format!(
        "name: go-hello\nprofile: go\nimage: ghcr.io/x/go-hello@sha256:{}\nport: 8101\n{}",
        "a".repeat(64),
        extra
    ))
    .expect("valid app")
}

fn unit_after<'a>(unit: &'a str, section: &str) -> &'a str {
    unit.split(section)
        .nth(1)
        .unwrap_or_else(|| panic!("unit has no {section} section:\n{unit}"))
}

#[test]
fn stop_path_and_publish_failure_guards_hold() {
    use platformd::runtime::helper::ApplyOutcome;

    let container = render(&app(""), "c").container;
    let service = unit_after(&container, "[Service]");
    let header = container.split("[Service]").next().unwrap_or("");

    assert!(
        !header.contains("SuccessExitStatus"),
        "systemd only honours SuccessExitStatus in [Service]:\n{header}"
    );
    assert!(
        !service.contains("Restart=always"),
        "Restart=always fights the BindsTo stop and re-enters start-limit accounting:\n{service}"
    );
    assert!(
        !container.contains("StartLimitBurst"),
        "an idle stop cycle must not exhaust a start limit:\n{container}"
    );

    assert_ne!(
        ApplyOutcome::HelperUnavailable("connection refused".into()),
        ApplyOutcome::Applied
    );
    assert_ne!(
        ApplyOutcome::HelperRejected("reload failed".into()),
        ApplyOutcome::Applied
    );
}
