use askama::Template;
use platformd::api::dashboard::{Dashboard, Nav};
use platformd::state::{Lifecycle, State, WorkloadState};
use std::collections::BTreeMap;

fn nav() -> Nav {
    Nav {
        viewer: Some("owner".into()),
        csrf: "token-123".into(),
        active: "dashboard",
        can_administer: true,
        can_audit: true,
        can_operate: true,
    }
}

fn state(workloads: &[(&str, Lifecycle, u16)]) -> State {
    let now = platformd::unix_now();
    State {
        generation: 7,
        backups: Default::default(),
        workloads: workloads
            .iter()
            .map(|(name, lifecycle, port)| {
                (
                    name.to_string(),
                    WorkloadState {
                        lifecycle: *lifecycle,
                        port: *port,
                        missing_env_file: None,
                        since: now.saturating_sub(120),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

fn render(state: &State, can_operate: bool) -> String {
    Dashboard::build(
        nav(),
        state,
        std::path::Path::new("/nonexistent-lastgood"),
        can_operate,
        None,
        None,
    )
    .render()
    .expect("render")
}

#[test]
fn renders_every_workload_as_a_row() {
    let html = render(
        &state(&[
            ("go-hello", Lifecycle::Running, 8101),
            ("py-worker", Lifecycle::Asleep, 8102),
        ]),
        true,
    );
    assert!(html.contains(r#"<td data-label="Name">go-hello</td>"#));
    assert!(html.contains(r#"<td data-label="Name">py-worker</td>"#));
    assert!(html.contains("8101"));
    assert!(html.contains("generation 7"));
}

#[test]
fn shows_an_empty_state_without_a_table() {
    let html = render(&state(&[]), false);
    assert!(html.contains("No workloads declared"));
    assert!(!html.contains("<table>"));
}

#[test]
fn lifecycle_is_a_data_attribute_for_styling() {
    let html = render(&state(&[("go-hello", Lifecycle::Failed, 8101)]), true);
    assert!(html.contains(r#"data-lifecycle="failed""#));
}

#[test]
fn escapes_untrusted_values() {
    let html = render(
        &state(&[("<script>x</script>", Lifecycle::Running, 8101)]),
        true,
    );
    assert!(!html.contains("<script>x</script>"), "{html}");
    assert!(html.contains("&#60;script&#62;"));
}

#[test]
fn operators_get_retry_and_reconcile_controls() {
    let html = render(&state(&[("go-hello", Lifecycle::Asleep, 8101)]), true);
    assert!(html.contains("/workloads/go-hello/retry"));
    assert!(html.contains("Reconcile now"));
    assert!(html.contains(r#"name="csrf" value="token-123""#));
}

#[test]
fn viewers_do_not_get_action_controls() {
    let html = render(&state(&[("go-hello", Lifecycle::Asleep, 8101)]), false);
    assert!(!html.contains("/workloads/go-hello/retry"));
    assert!(!html.contains("Reconcile now"));
}

#[test]
fn healthy_rows_do_not_render_an_empty_next_step() {
    // On a phone every row is stacked, so an empty "Next step" label reads as
    // a broken field rather than as "nothing to do".
    let html = render(&state(&[("go-hello", Lifecycle::Running, 8101)]), true);
    assert!(
        !html.contains(r#"data-label="Next step""#),
        "a healthy workload must not print an empty labelled row: {html}"
    );
}

#[test]
fn unconfigured_rows_name_the_missing_file() {
    let mut state = state(&[("go-hello", Lifecycle::Unconfigured, 8101)]);
    state
        .workloads
        .get_mut("go-hello")
        .unwrap()
        .missing_env_file = Some("/home/apps/.config/apps/go-hello.env (missing)".into());
    let html = render(&state, true);
    assert!(
        html.contains("/home/apps/.config/apps/go-hello.env"),
        "{html}"
    );
    assert!(html.contains("then retry go-hello"));
}

#[test]
fn refresh_interval_is_declared_in_the_page() {
    let html = render(&state(&[]), false);
    assert!(html.contains(r#"http-equiv="refresh" content="5""#));
}

#[test]
fn age_is_human_readable() {
    let html = render(&state(&[("go-hello", Lifecycle::Asleep, 8101)]), true);
    assert!(html.contains("2m ago"), "{html}");
}
