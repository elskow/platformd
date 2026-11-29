use askama::Template;
use platform_control::history::{History, Point};
use platform_control::views::{Chart, Nav};
use platform_runtime::metrics::{Load, Memory, Nginx, Uptime};
use platform_runtime::workloads::{Lifecycle, State, WorkloadState};
use std::collections::BTreeMap;

fn nav() -> Nav {
    Nav {
        viewer: Some("owner".into()),
        viewer_initial: "O".into(),
        csrf: "token-123".into(),
        active: "dashboard",
        can_administer: true,
        can_audit: true,
        can_operate: true,
    }
}

fn state(workloads: &[(&str, Lifecycle, u16)]) -> State {
    let now = platform_control::unix_now();
    State {
        generation: 7,
        backups: Default::default(),
        stopped_deployments: Default::default(),
        workloads: workloads
            .iter()
            .map(|(name, lifecycle, port)| {
                (
                    name.to_string(),
                    WorkloadState {
                        kind: platform_core::Kind::Web,
                        deployment: None,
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
    render_with(state, can_operate, History::default(), None)
}

fn render_with(state: &State, can_operate: bool, history: History, nginx: Option<Nginx>) -> String {
    let summary = platform_control::views::summarise(
        state,
        &history,
        nginx,
        Memory {
            total_kib: 4_096_000,
            available_kib: 3_000_000,
        },
        Load {
            one: 0.42,
            five: 0.55,
            fifteen: 0.61,
        },
        Uptime { seconds: 90_061 },
    );
    platform_control::views::Dashboard::build(
        nav(),
        state,
        std::path::Path::new("/nonexistent-lastgood"),
        can_operate,
        None,
        None,
    )
    .with_metrics(summary)
    .render()
    .expect("render")
}

fn history_with(samples: usize) -> History {
    let mut history = History::default();
    for tick in 0..samples {
        history.record(Point {
            at: 1_000 + tick as u64 * 30,
            cpu_load: 0.2 + (tick as f32 * 0.01),
            memory_used_kib: 900_000 + tick as u64 * 1_000,
            memory_total_kib: 4_096_000,
            requests_delta: (tick % 5) as u64 * 3,
            nginx_requests: (tick as u64) * 10,
        });
    }
    history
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
    assert!(html.contains(r#"<span class="cell-main">go-hello</span>"#));
    assert!(html.contains(r#"<span class="cell-main">py-worker</span>"#));
    assert!(html.contains("8101"));
}

#[test]
fn shows_an_empty_state_without_a_table() {
    let html = render(&state(&[]), false);
    assert!(html.contains("No components yet"));
    assert!(!html.contains("<table>"));
}

#[test]
fn lifecycle_renders_as_a_status_class() {
    let html = render(&state(&[("go-hello", Lifecycle::Failed, 8101)]), true);
    assert!(html.contains(r#"class="status status-failed""#));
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
    assert!(html.contains(">Reconcile<"));
    assert!(html.contains(r#"name="csrf" value="token-123""#));
}

#[test]
fn viewers_do_not_get_action_controls() {
    let html = render(&state(&[("go-hello", Lifecycle::Asleep, 8101)]), false);
    assert!(!html.contains("/workloads/go-hello/retry"));
    assert!(!html.contains(">Reconcile<"));
}

#[test]
fn healthy_rows_say_explicitly_that_nothing_is_needed() {
    let html = render(&state(&[("go-hello", Lifecycle::Running, 8101)]), true);
    assert!(
        html.contains(r#"data-label="Next step" class="dim">Nothing needed"#),
        "a healthy workload states it needs no action: {html}"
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

#[test]
fn summary_counts_come_from_real_state() {
    let html = render(
        &state(&[
            ("a", Lifecycle::Running, 8101),
            ("b", Lifecycle::Running, 8102),
            ("c", Lifecycle::Asleep, 8103),
            ("d", Lifecycle::Failed, 8104),
        ]),
        true,
    );
    assert!(html.contains(r#"<span class="stat-value">2<span class="stat-unit">/ 4</span>"#));
    assert!(html.contains("1 asleep"));
    assert!(html.contains("1 failed"));
}

#[test]
fn memory_card_reports_the_measured_value() {
    let html = render(&state(&[]), false);
    assert!(
        html.contains("27%"),
        "used 1096 of 4096 MiB is 26.8%: {html}"
    );
    assert!(html.contains("1.0 GiB of 3.9 GiB"), "{html}");
}

#[test]
fn without_history_the_charts_say_so_instead_of_drawing() {
    let html = render(&state(&[]), false);
    assert!(html.contains("collecting…"));
    assert!(!html.contains("<svg class=\"chart\""));
}

#[test]
fn with_history_the_chart_is_a_real_path() {
    let html = render_with(&state(&[]), true, history_with(12), None);
    assert!(html.contains(r#"<svg class="chart""#), "{html}");
    assert!(html.contains(r#"<path class="chart-line" d="M0.0,"#));
    assert!(html.contains(r#"<path class="chart-area""#));
}

#[test]
fn nginx_counter_drives_the_edge_traffic_card() {
    let nginx = Nginx {
        active: 3,
        requests: 14_559,
        ..Nginx::default()
    };
    let html = render_with(&state(&[]), true, history_with(5), Some(nginx));
    assert!(html.contains(r#"<span class="stat-value">3</span>"#));
    assert!(html.contains("nginx counters"));
}

#[test]
fn missing_nginx_status_is_reported_not_faked() {
    let html = render(&state(&[]), false);
    assert!(html.contains("status endpoint unreachable"));
    assert!(!html.contains(r#"<span class="stat-value">0</span>"#));
}

#[test]
fn chart_rejects_a_single_sample() {
    let chart = Chart::build(
        &history_with(1),
        |point| point.memory_percent(),
        600.0,
        90.0,
    );
    assert!(!chart.has_data);
}

#[test]
fn axis_names_the_band_edges_not_the_full_range() {
    let mut history = History::default();
    for tick in 0..6 {
        history.record(Point {
            at: 1_000 + tick * 30,
            cpu_load: 0.2,
            memory_used_kib: 1_180_000 + (tick % 2) * 8_000,
            memory_total_kib: 4_096_000,
            requests_delta: 4,
            nginx_requests: tick * 4,
        });
    }
    let html = render_with(&state(&[]), true, history, None);
    assert!(
        !html.contains("<span>0%</span><span>100%</span>"),
        "a flat 0-100 axis hides the trend it is drawn from: {html}"
    );
    assert!(html.contains("%</span>"), "{html}");
}

#[test]
fn live_region_polls_and_links_deployments() {
    let mut full = state(&[
        ("shop-web", Lifecycle::Running, 8101),
        ("shop-db", Lifecycle::Running, 5432),
    ]);
    for workload in full.workloads.values_mut() {
        workload.deployment = Some("shop".into());
    }
    let html = render(&full, true);
    assert!(html.contains(
        r##"<div id="live" hx-get="/" hx-trigger="every 5s" hx-select="#live" hx-swap="outerHTML">"##
    ));
    assert!(
        html.contains(r#"<a class="btn btn-primary" href="/deployments/new">New deployment</a>"#)
    );
    assert!(html.contains(r#"<a class="btn btn-ghost" href="/apps/new">Add component</a>"#));
    assert!(html.contains(r#"id="deploy-shop""#));
    assert!(html.contains(r#"<a class="mono" href="/apps/shop-web/edit">shop-web</a>"#));
    assert!(html.contains(r#"hx-post="/workloads/shop-web/retry""#));
    assert!(html.contains(r#"hx-post="/deployments/shop/start""#));
    assert!(html.contains(r#"http-equiv="refresh""#));
}

#[test]
fn empty_state_offers_both_paths() {
    let html = render(&state(&[]), true);
    assert!(html.contains(r#"href="/deployments/new">New deployment</a>"#));
    assert!(html.contains(r#"href="/apps/new">Add component</a>"#));
}

#[test]
fn layout_loads_the_versioned_scripts() {
    let html = render(&state(&[]), true);
    assert!(html.contains(platform_control::urls::STATIC_HTMX));
    assert!(html.contains(platform_control::urls::STATIC_CONSOLE));
}
