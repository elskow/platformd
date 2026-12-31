use platformd::history::{History, Point};
use platformd::runtime::metrics::{Load, Memory, Nginx, Uptime};
use platformd::runtime::projects::Origin;
use platformd::runtime::workloads::{Lifecycle, State, WorkloadState};
use platformd::views::apps::app_row;
use platformd::views::{summarise, Chart, Summary};
use std::collections::{BTreeMap, BTreeSet};

fn tick_as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

fn tick_as_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn state(workloads: &[(&str, Lifecycle, u16)]) -> State {
    let now = platformd::unix_now();
    State {
        generation: 7,
        backups: BTreeMap::default(),
        stopped_deployments: BTreeSet::default(),
        retired: BTreeMap::default(),
        workloads: workloads
            .iter()
            .map(|(name, lifecycle, port)| {
                (
                    name.to_string(),
                    WorkloadState {
                        kind: platform_domain::Kind::Web,
                        deployment: None,
                        lifecycle: *lifecycle,
                        port: *port,
                        always_on: false,
                        missing_env_file: None,
                        since: now.saturating_sub(120),
                        last_active: 0,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

fn summary_with(history: &History, nginx: Option<Nginx>) -> Summary {
    summarise(
        &State::default(),
        history,
        nginx,
        Memory {
            total_kib: 4_096_000,
            available_kib: 3_000_000,
            ..Memory::default()
        },
        Load {
            one: 0.42,
            five: 0.55,
            fifteen: 0.61,
        },
        Uptime { seconds: 90_061 },
    )
}

fn history_with(samples: usize) -> History {
    let mut history = History::default();
    for tick in 0..samples {
        history.record(Point {
            at: 1_000 + tick_as_u64(tick) * 30,
            cpu_load: 0.2 + (tick_as_f32(tick) * 0.01),
            memory_used_kib: 900_000 + tick_as_u64(tick) * 1_000,
            memory_total_kib: 4_096_000,
            requests_delta: tick_as_u64(tick % 5) * 3,
            nginx_requests: tick_as_u64(tick) * 10,
        });
    }
    history
}

#[test]
fn a_healthy_app_stays_out_of_the_attention_table() {
    let model =
        platformd::views::Dashboard::build(&state(&[("go-hello", Lifecycle::Running, 8101)]));
    assert!(
        model.attention.is_empty(),
        "a healthy app is not a task: {:?}",
        model.attention
    );
}

#[test]
fn a_failing_app_is_named_with_its_state() {
    let model =
        platformd::views::Dashboard::build(&state(&[("go-hello", Lifecycle::Failed, 8101)]));
    let row = model.attention.first().expect("the failing app");
    assert_eq!(row.name, "go-hello");
    assert_eq!(row.lifecycle, "failed");
    assert!(!row.remedy.is_empty(), "a failing app names its next step");
}

#[test]
fn unconfigured_rows_name_the_next_step() {
    let mut state = state(&[("go-hello", Lifecycle::Unconfigured, 8101)]);
    state
        .workloads
        .get_mut("go-hello")
        .unwrap()
        .missing_env_file = Some("/home/apps/.config/apps/go-hello.env (missing)".into());
    let model = platformd::views::Dashboard::build(&state);
    let row = model.attention.first().expect("the unconfigured app");
    assert!(row.remedy.contains("retry"), "{:?}", row.remedy);
    assert!(
        !row.remedy.contains("/home/apps/.config/apps"),
        "the model must not leak node paths: {:?}",
        row.remedy
    );
}

#[test]
fn attention_total_counts_every_app_not_only_the_failing_ones() {
    let model = platformd::views::Dashboard::build(&state(&[
        ("a", Lifecycle::Running, 8101),
        ("b", Lifecycle::Running, 8102),
        ("c", Lifecycle::Asleep, 8103),
        ("d", Lifecycle::Failed, 8104),
    ]));
    assert_eq!(model.attention.len(), 1);
    assert_eq!(model.attention_total, 4);
}

#[test]
fn summary_counts_come_from_real_state() {
    let state = state(&[
        ("a", Lifecycle::Running, 8101),
        ("b", Lifecycle::Running, 8102),
        ("c", Lifecycle::Asleep, 8103),
        ("d", Lifecycle::Failed, 8104),
    ]);
    let summary = summarise(
        &state,
        &History::default(),
        None,
        Memory::default(),
        Load::default(),
        Uptime::default(),
    );
    assert_eq!(summary.running, 2);
    assert_eq!(summary.asleep, 1);
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.total, 4);
}

#[test]
fn memory_card_reports_the_measured_value() {
    let summary = summary_with(&History::default(), None);
    assert_eq!(summary.memory_percent, "27%");
    assert_eq!(summary.memory_total, "3.9 GiB");
}

#[test]
fn without_history_the_charts_say_so_instead_of_drawing() {
    let summary = summary_with(&History::default(), None);
    assert!(!summary.memory_chart.has_data);
    assert!(!summary.requests_chart.has_data);
    assert!(!summary.has_history);
}

#[test]
fn with_history_the_chart_carries_points() {
    let summary = summary_with(&history_with(12), None);
    assert!(summary.memory_chart.has_data);
    assert_eq!(summary.memory_chart.points.len(), 12);
    assert_eq!(summary.requests_chart.points.len(), 12);
}

#[test]
fn nginx_counter_drives_the_edge_traffic_card() {
    let nginx = Nginx {
        active: 3,
        requests: 14_559,
        ..Nginx::default()
    };
    let summary = summary_with(&history_with(5), Some(nginx));
    assert_eq!(summary.active_connections, "3");
    assert!(summary.has_nginx);
}

#[test]
fn missing_nginx_status_is_reported_not_faked() {
    let summary = summary_with(&History::default(), None);
    assert_eq!(summary.active_connections, "-");
    assert!(!summary.has_nginx);
}

#[test]
fn chart_rejects_a_single_sample() {
    let chart = Chart::build(&history_with(1), Point::memory_percent);
    assert!(!chart.has_data);
    assert_eq!(chart.points.len(), 0);
}

#[test]
fn memory_chart_points_carry_samples_and_details() {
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
    let summary = summary_with(&history, None);
    let chart = &summary.memory_chart;
    assert_eq!(chart.points.len(), 6);
    assert!(chart.has_data);
    for point in &chart.points {
        let detail = point.detail.as_deref().expect("memory point detail");
        assert!(
            detail.ends_with("MiB") || detail.ends_with("GiB"),
            "memory detail names a unit: {detail}"
        );
    }
    assert_eq!(chart.points[0].detail.as_deref(), Some("1.1 GiB"));
}

#[test]
fn dashboard_summary_omits_unused_chart_geometry() {
    let summary = summary_with(&history_with(180), None);
    let body = serde_json::to_string(&summary).expect("summary serializes");
    let value = serde_json::from_str::<serde_json::Value>(&body).expect("summary JSON");
    for (name, chart) in [
        ("memory_chart", &value["memory_chart"]),
        ("requests_chart", &value["requests_chart"]),
    ] {
        assert_eq!(chart["has_data"], true, "{name} has_data");
        assert_eq!(
            chart["points"].as_array().map(Vec::len),
            Some(180),
            "{name} points"
        );
        for key in ["path", "area", "min_label", "max_label", "y_min", "y_max"] {
            assert!(chart.get(key).is_none(), "{name} must not carry {key}");
        }
    }
    assert!(
        body.len() < 20_000,
        "dashboard summary is {} bytes; expected < 20000",
        body.len()
    );
    println!("dashboard_summary_bytes={}", body.len());
}

#[test]
fn uptime_is_human_not_seconds() {
    let summary = summary_with(&History::default(), None);
    assert_eq!(summary.uptime, "1d 1h");
}

const DIGEST: &str = "@sha256:1111111111111111111111111111111111111111111111111111111111111111";

fn app(kind: platform_domain::Kind, name: &str) -> platform_domain::App {
    let port_line = match kind {
        platform_domain::Kind::Web | platform_domain::Kind::Job => "",
        platform_domain::Kind::Service => "    port: 5432\n",
    };
    let raw = format!(
        "apps:\n  - name: {name}\n    kind: {}\n    image: registry/{name}:1{DIGEST}\n{port_line}",
        match kind {
            platform_domain::Kind::Web => "web",
            platform_domain::Kind::Service => "service",
            platform_domain::Kind::Job => "job",
        }
    );
    platform_domain::parse(&raw).expect("valid yaml").remove(0)
}

#[test]
fn only_traffic_serving_kinds_get_a_url() {
    let suffix = "helmyl.com";
    let web = app_row(
        &app(platform_domain::Kind::Web, "web"),
        None,
        false,
        suffix,
        &Origin::Local,
        &[],
    );
    assert_eq!(web.url.as_deref(), Some("https://web.helmyl.com"));
    assert!(web.routed);
    let disabled_route = vec![platform_domain::RouteSource {
        name: platform_domain::Name::new("web").unwrap(),
        host: None,
        disabled: true,
    }];
    let unrouted_web = app_row(
        &app(platform_domain::Kind::Web, "web"),
        None,
        false,
        suffix,
        &Origin::Local,
        &disabled_route,
    );
    assert_eq!(
        unrouted_web.url, None,
        "disabled web app exposes no fake URL"
    );
    assert!(!unrouted_web.routed);
    let service = app_row(
        &app(platform_domain::Kind::Service, "api-db"),
        None,
        false,
        suffix,
        &Origin::Local,
        &[],
    );
    assert_eq!(service.url, None, "a service has no route");
    assert_eq!(service.lifecycle, Lifecycle::Unconfigured);
    assert_eq!(service.remedy, "", "a service has no remedy to offer");
}

#[test]
fn the_url_follows_the_host_rules() {
    let web = app(platform_domain::Kind::Web, "web");
    let route = vec![platform_domain::RouteSource {
        name: platform_domain::Name::new("web").unwrap(),
        host: None,
        disabled: false,
    }];
    assert_eq!(
        app_row(&web, None, false, "", &Origin::Local, &route).url,
        None,
        "an empty suffix yields no URL"
    );
    assert_eq!(
        app_row(&web, None, false, ".helmyl.com.", &Origin::Local, &route)
            .url
            .as_deref(),
        Some("https://web.helmyl.com")
    );
    assert_eq!(
        app_row(&web, None, false, "bad suffix!", &Origin::Local, &route).url,
        None,
        "an invalid suffix yields no URL"
    );
}
