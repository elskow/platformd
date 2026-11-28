use askama::Template;

#[derive(Debug, Clone, Default)]
pub struct Nav {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
}

impl Nav {
    pub fn for_account(account: &crate::auth::Account, csrf: String, active: &'static str) -> Self {
        let initial = account
            .username
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_default();
        Nav {
            viewer: Some(account.username.clone()),
            viewer_initial: initial,
            csrf,
            active,
            can_administer: account.can_administer_users(),
            can_audit: account.can_administer_users(),
            can_operate: account.can_operate(),
        }
    }
}

#[derive(Template)]
#[template(path = "dashboard.html")]
pub struct Dashboard {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub generation: u64,
    pub refresh_secs: u64,
    pub workloads: Vec<WorkloadRow>,
    pub deployments: Vec<DeploymentRow>,
    pub notice: Option<String>,
    pub error: Option<String>,
    pub summary: Summary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeploymentRow {
    pub name: String,
    pub members: Vec<WorkloadRow>,
    pub running: usize,
    pub total: usize,
    pub target_unit: String,
    /// Members count as up when they are serving or, for a web workload,
    /// asleep: the badge and the count must agree.
    pub healthy: usize,
    pub state: &'static str,
}

fn is_healthy(row: &WorkloadRow) -> bool {
    match row.lifecycle {
        "running" => true,
        "asleep" => row.kind == "web",
        _ => false,
    }
}

fn is_idle(row: &WorkloadRow) -> bool {
    matches!(row.lifecycle, "stopped" | "asleep")
}

pub fn deployment_rows(workloads: &[WorkloadRow]) -> Vec<DeploymentRow> {
    let mut grouped: std::collections::BTreeMap<String, Vec<WorkloadRow>> =
        std::collections::BTreeMap::new();
    for row in workloads {
        if let Some(name) = &row.deployment {
            grouped.entry(name.clone()).or_default().push(row.clone());
        }
    }
    grouped
        .into_iter()
        .map(|(name, members)| {
            let running = members
                .iter()
                .filter(|row| row.lifecycle == "running")
                .count();
            let mut healthy = members.iter().filter(|row| is_healthy(row)).count();
            let total = members.len();
            let state = if healthy == total {
                "running"
            } else if running == 0 && members.iter().all(is_idle) {
                // A sleeping web member is up only while its socket is armed.
                // With the deployment stopped that is not the case, so the
                // count has to follow the badge down.
                healthy = 0;
                "stopped"
            } else {
                "partial"
            };
            DeploymentRow {
                target_unit: format!("deployment-{name}.target"),
                name,
                members,
                running,
                healthy,
                total,
                state,
            }
        })
        .collect()
}

impl Dashboard {
    pub fn build(
        nav: Nav,
        state: &crate::state::State,
        lastgood: &std::path::Path,
        can_operate: bool,
        notice: Option<String>,
        error: Option<String>,
    ) -> Self {
        let summary = Summary::default();
        let workloads = rows(state, lastgood);
        let deployments = deployment_rows(&workloads);
        Dashboard {
            viewer: nav.viewer,
            viewer_initial: nav.viewer_initial,
            csrf: nav.csrf,
            active: nav.active,
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate,
            generation: state.generation,
            refresh_secs: crate::views::REFRESH_SECS,
            workloads,
            deployments,
            notice,
            error,
            summary,
        }
    }

    pub fn with_metrics(mut self, summary: Summary) -> Self {
        self.summary = summary;
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub running: usize,
    pub asleep: usize,
    pub failed: usize,
    pub unconfigured: usize,
    pub total: usize,
    pub memory_used: String,
    pub memory_total: String,
    pub memory_percent: String,
    pub memory_bar_percent: f32,
    pub memory_spark: String,
    pub load_one: String,
    pub load_five: String,
    pub load_fifteen: String,
    pub load_percent: f32,
    pub load_spark: String,
    pub requests_spark: String,
    pub requests_window: String,
    pub window_minutes: String,
    pub active_connections: String,
    pub uptime: String,
    pub samples: String,
    pub has_history: bool,
    pub has_nginx: bool,
    pub memory_chart: Chart,
    pub requests_chart: Chart,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chart {
    pub path: String,
    pub area: String,
    pub max_label: String,
    pub min_label: String,
    pub has_data: bool,
    pub y_max: f32,
    pub y_min: f32,
}

impl Chart {
    pub fn build(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        width: f32,
        height: f32,
    ) -> Self {
        Chart::build_with_domain(history, value, width, height, (0.0, 0.0))
    }

    pub fn build_with_domain(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        width: f32,
        height: f32,
        domain: (f32, f32),
    ) -> Self {
        let points = history
            .points()
            .iter()
            .map(|point| value(*point))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Chart::default();
        }
        let (min, max) = match domain {
            (low, high) if high > low => (low, high),
            _ => {
                let max = points.iter().copied().fold(0.0f32, f32::max).max(1.0);
                let min = points.iter().copied().fold(f32::MAX, f32::min).min(max);
                (min, max)
            }
        };
        let span = (max - min).max(0.0001);
        let step = width / (points.len() - 1) as f32;
        let mut path = String::new();
        for (index, value) in points.iter().enumerate() {
            let x = index as f32 * step;
            let y = height - ((value - min) / span) * height;
            if index == 0 {
                path.push_str(&format!("M{x:.1},{y:.1}"));
            } else {
                path.push_str(&format!(" L{x:.1},{y:.1}"));
            }
        }
        let area = format!("{path} L{width:.1},{height:.1} L0,{height:.1} Z");
        Chart {
            path,
            area,
            max_label: format_value(max),
            min_label: format_value(min),
            has_data: true,
            y_max: max,
            y_min: min,
        }
    }
}

fn format_value(value: f32) -> String {
    if (value.round() - value).abs() < 0.05 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

fn memory_band(history: &crate::history::History) -> (f32, f32) {
    let values = history
        .points()
        .iter()
        .map(|point| point.memory_percent())
        .collect::<Vec<_>>();
    if values.len() < 2 {
        return (0.0, 0.0);
    }
    let low = values.iter().copied().fold(f32::MAX, f32::min);
    let high = values.iter().copied().fold(0.0f32, f32::max);
    let pad = ((high - low) * 0.25).max(1.0);
    ((low - pad).max(0.0), (high + pad).min(100.0))
}

pub fn summarise(
    state: &crate::state::State,
    history: &crate::history::History,
    nginx: Option<platform_runtime::metrics::Nginx>,
    memory: platform_runtime::metrics::Memory,
    load: platform_runtime::metrics::Load,
    uptime: platform_runtime::metrics::Uptime,
) -> Summary {
    use crate::state::Lifecycle;
    let count = |lifecycle: Lifecycle| {
        state
            .workloads
            .values()
            .filter(|workload| workload.lifecycle == lifecycle)
            .count()
    };
    let recent = history.points().iter().rev().take(10).collect::<Vec<_>>();
    let requests_recent = recent.iter().map(|point| point.requests_delta).sum::<u64>();
    let span_secs = match (recent.last(), recent.first()) {
        (Some(oldest), Some(newest)) if newest.at > oldest.at => newest.at - oldest.at,
        _ => 0,
    };
    let window_minutes = if span_secs == 0 {
        "no window yet".to_string()
    } else if span_secs < 120 {
        format!("{span_secs}s")
    } else {
        format!("{}m", span_secs / 60)
    };
    Summary {
        running: count(Lifecycle::Running),
        asleep: count(Lifecycle::Asleep),
        failed: count(Lifecycle::Failed),
        unconfigured: count(Lifecycle::Unconfigured),
        total: state.workloads.len(),
        memory_used: format_mib(memory.used_kib()),
        memory_total: format_mib(memory.total_kib),
        memory_percent: format!("{:.0}%", memory.used_percent()),
        memory_bar_percent: memory.used_percent().clamp(0.0, 100.0),
        memory_spark: history.spark(|point| point.memory_percent(), 40),
        load_one: format!("{:.2}", load.one),
        load_five: format!("{:.2}", load.five),
        load_fifteen: format!("{:.2}", load.fifteen),
        load_percent: (load.one * 100.0).clamp(0.0, 100.0),
        load_spark: history.spark(|point| point.cpu_load, 40),
        requests_spark: history.spark(|point| point.requests_delta as f32, 40),
        requests_window: requests_recent.to_string(),
        window_minutes,
        active_connections: nginx
            .map(|nginx| nginx.active.to_string())
            .unwrap_or_else(|| "—".into()),
        uptime: format_uptime(uptime.seconds),
        samples: history.points().len().to_string(),
        has_history: !history.is_empty(),
        has_nginx: nginx.is_some(),
        memory_chart: Chart::build_with_domain(
            history,
            |point| point.memory_percent(),
            600.0,
            90.0,
            memory_band(history),
        ),
        requests_chart: Chart::build(history, |point| point.requests_delta as f32, 600.0, 90.0),
    }
}

fn format_mib(kib: u64) -> String {
    if kib == 0 {
        return "—".into();
    }
    let mib = kib as f64 / 1024.0;
    if mib >= 1024.0 {
        format!("{:.1} GiB", mib / 1024.0)
    } else {
        format!("{mib:.0} MiB")
    }
}

fn format_uptime(seconds: u64) -> String {
    if seconds == 0 {
        return "—".into();
    }
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub const REFRESH_SECS: u64 = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct WorkloadRow {
    pub name: String,
    pub lifecycle: &'static str,
    pub kind: &'static str,
    pub port: u16,
    pub since: String,
    pub remedy: String,
    pub detail: String,
    pub has_lastgood: bool,
    pub deployment: Option<String>,
}

fn rows(state: &crate::state::State, lastgood: &std::path::Path) -> Vec<WorkloadRow> {
    state
        .workloads
        .iter()
        .map(|(name, workload)| {
            let guidance = crate::guidance::for_workload(name, workload);
            WorkloadRow {
                name: name.clone(),
                lifecycle: workload.lifecycle.as_str(),
                kind: workload.kind.label(),
                port: workload.port,
                since: format_age(workload.since),
                remedy: guidance.remedy_text(),
                detail: guidance.detail_text(),
                has_lastgood: lastgood.join(name).is_dir(),
                deployment: workload.deployment.clone(),
            }
        })
        .collect()
}

fn format_age(since: u64) -> String {
    let now = crate::unix_now();
    let age = now.saturating_sub(since);
    match age {
        0..=59 => format!("{age}s ago"),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}
